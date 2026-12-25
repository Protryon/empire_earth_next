//! Goal keys encode generational IDs in the world's goal arena. The arena owns both
//! the base fields and the kind-specific state. Release each arena borrow before
//! invoking a host callback, including destruction and cloning.
// `c_long` and `c_ulong` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

mod call;

use crate::ids::{GoalId, PatrolGroupId, PlayerHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
#[cfg(test)]
use crate::unit_ids::EEUnitCategory;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::EEUnitTriggerID;
use crate::units::rust_goal::{GoalAction, GoalArgs};

use crate::units::rust_goal::{EeUnitsGoalHost, EeUnitsGoalIo, GoalArchive, GoalContext, GoalEffect, GoalUpdate};
use crate::world::goal::Goals;
use crate::world::state::World;
use ee_base::fs::ResultCode as _;

#[cfg(not(test))]
pub use call::capture_location_in;
pub(crate) use call::debug_line;
pub(super) use call::GoalCall;
pub use call::{dump_goal, invoke_in, invoke_io_in, start_action_in};

/// Runs `f` with a mutable borrow of the simulation's [`Goals`] arena.
#[cfg(test)]
pub(super) fn with_goals_mut<R>(f: impl FnOnce(&mut Goals) -> R) -> R {
    crate::world::game_hooks::with_world_mut(|w| f(w.goals_mut()))
}

/// The kind of a live goal in `w`.
pub fn goal_kind_at_in(w: &World, goal: impl Into<Option<GoalId>>) -> Option<EEUnitGoalKind> {
    w.goals().kind(goal)
}

/// The diagnostic line reports the base kind byte and the low 32 bits
/// of the same order's checksum.
pub fn checksum_entry(world: &World, goal: impl Into<Option<GoalId>>) -> (u8, u32) {
    let record = GoalRecord::in_world(world, goal);
    (record.base.map_or(0, |g| g.kind as u8), record.checksum() as u32)
}

/// A goal object's `id` in `w` (0 for none/stale).
pub fn goal_id_at_in(w: &World, goal: impl Into<Option<GoalId>>) -> u32 {
    w.goals().get(goal).map_or(0, |x| x.id)
}

/// A goal object's `mB1C` flag in `w` (false for none/stale).
pub fn goal_b1c_in(w: &World, goal: impl Into<Option<GoalId>>) -> bool {
    w.goals().get(goal).is_some_and(|x| x.b1c)
}

/// A goal object's `mB1C` flag (false for none/stale).
#[cfg(test)]
pub fn goal_b1c(goal: impl Into<Option<GoalId>>, sim_world: &crate::World) -> bool {
    goal_base(goal, sim_world).is_some_and(|base| base.b1c)
}

/// A goal object's `mB1D` flag in `w` (false for none/stale).
pub fn goal_b1d_in(w: &World, goal: impl Into<Option<GoalId>>) -> bool {
    w.goals().get(goal).is_some_and(|x| x.b1d)
}

/// Sets a goal object's `mB1D` flag in `w`.
pub fn goal_set_b1d_in(w: &mut World, goal: impl Into<Option<GoalId>>, value: bool) {
    if let Some(x) = w.goals_mut().get_mut(goal) {
        x.b1d = value;
    }
}

/// A goal object's `mPathAttempts` in `w` (0 for none/stale).
pub fn goal_path_attempts_in(w: &World, goal: impl Into<Option<GoalId>>) -> i32 {
    w.goals().get(goal).map_or(0, |x| x.path_attempts)
}

/// Sets a goal object's `mPathAttempts` in `w`.
pub fn goal_set_path_attempts_in(w: &mut World, goal: impl Into<Option<GoalId>>, value: i32) {
    if let Some(x) = w.goals_mut().get_mut(goal) {
        x.path_attempts = value;
    }
}

/// A restart updates the command and path attempts on the same generation.
/// Only attack goals implement the extra reset, clearing their sidestep count.
/// This is a local field edit, so don't dispatch another read and write.
pub(super) fn update_attempts(
    goals: &mut Goals,
    goal: impl Into<Option<GoalId>>,
    value: i32,
    action: Option<EEUnitActionID>,
    _explicit_host: bool,
) {
    #[cfg(test)]
    let reset_sidestep = _explicit_host || goals.executes_orders();
    let Some(g) = goals.get_mut(goal) else { return };
    if let Some(action) = action {
        g.action = action;
    }
    g.path_attempts = value;
    #[cfg(test)]
    if !reset_sidestep {
        return;
    }
    if value == 0 && g.kind == EEUnitGoalKind::kGoalAttackUnit {
        match &mut g.state {
            crate::world::GoalKind::AttackUnit(attack) => attack.sidestep = 0,
            _ => g.state = crate::world::GoalKind::AttackUnit(Default::default()),
        }
    }
}

/// Adds `delta` (wrapping) to a goal object's `mPathAttempts` in `w`.
pub fn goal_add_path_attempts_in(w: &mut World, goal: impl Into<Option<GoalId>>, delta: i32) {
    if let Some(x) = w.goals_mut().get_mut(goal) {
        x.path_attempts = x.path_attempts.wrapping_add(delta);
    }
}

/// A goal object's `is_active` flag in `w` (false for none/stale).
pub fn goal_is_active_in(w: &World, goal: impl Into<Option<GoalId>>) -> bool {
    w.goals().get(goal).is_some_and(|x| x.is_active)
}

/// A goal object's `start_time` in `w` (0 for none/stale).
pub fn goal_start_time_in(w: &World, goal: impl Into<Option<GoalId>>) -> u32 {
    w.goals().get(goal).map_or(0, |x| x.start_time)
}

/// A goal object's `mCreationTime` in `w` (0 for none/stale).
pub fn goal_creation_time_in(w: &World, goal: impl Into<Option<GoalId>>) -> u32 {
    w.goals().get(goal).map_or(0, |x| x.creation_time)
}

/// Sets a goal object's `action` in `w`.
pub fn goal_set_action_in(w: &mut World, goal: impl Into<Option<GoalId>>, value: EEUnitActionID) {
    if let Some(x) = w.goals_mut().get_mut(goal) {
        x.action = value;
    }
}

/// Sets a goal object's `start_time` in `w`.
pub fn goal_set_start_time_in(w: &mut World, goal: impl Into<Option<GoalId>>, value: u32) {
    if let Some(x) = w.goals_mut().get_mut(goal) {
        x.start_time = value;
    }
}

/// A unit action starts its current goal at the time read from the same World.
pub(super) fn start_current(world: &mut World, unit: UnitHandle) {
    let Some(goal) = world.units().get_by_handle(unit).and_then(|u| u.complex.goal_state) else { return };
    let now = world.game_time_ms();
    goal_set_start_time_in(world, goal, now);
}

/// Sets a goal object's `id` in `w`.
pub fn goal_set_id_in(w: &mut World, goal: impl Into<Option<GoalId>>, value: u32) {
    if let Some(x) = w.goals_mut().get_mut(goal) {
        x.id = value;
    }
}

/// Sets a goal object's `id`.
#[cfg(test)]
pub fn goal_set_id(goal: impl Into<Option<GoalId>>, value: u32) {
    with_goals_mut(|g| {
        if let Some(x) = g.get_mut(goal) {
            x.id = value;
        }
    });
}

/// Snapshot of a goal's base fields (for queries and tests).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoalBaseSnapshot {
    pub is_active: bool,
    pub kind: EEUnitGoalKind,
    /// `action` (the action the goal starts: `kActionIdle` when made)
    pub action: EEUnitActionID,
    pub start_time: u32,
    pub creation_time: u32,
    /// `id`: the goal's number (`sGoalCounter`'s value when made)
    pub id: u32,
    pub path_attempts: i32,
    pub b1c: bool,
    pub b1d: bool,
}

/// Returns a copy of a live goal's base fields from `w`, if present.
pub fn goal_base_in(w: &World, goal: impl Into<Option<GoalId>>) -> Option<GoalBaseSnapshot> {
    w.goals().get(goal).map(snapshot)
}

fn snapshot(x: &crate::world::goal::Goal) -> GoalBaseSnapshot {
    GoalBaseSnapshot {
        is_active: x.is_active,
        kind: x.kind,
        action: x.action,
        start_time: x.start_time,
        creation_time: x.creation_time,
        id: x.id,
        path_attempts: x.path_attempts,
        b1c: x.b1c,
        b1d: x.b1d,
    }
}

/// Borrow the base and its actual body together. Standalone archive fixtures
/// can have a body without a base. No borrowed records escape read_goal.
#[derive(Clone, Copy)]
pub(crate) struct GoalRecord<'a> {
    pub(crate) world: &'a World,
    pub(crate) base: Option<&'a crate::world::Goal>,
    pub(crate) attempts: i32,
    pub(crate) kind: Option<&'a crate::world::GoalKind>,
}

impl<'a> GoalRecord<'a> {
    pub(crate) fn in_world(world: &'a World, goal: impl Into<Option<GoalId>>) -> Self {
        let goal = goal.into();
        Self::from_base(world, goal, world.goals().get(goal))
    }

    fn from_base(world: &'a World, _goal: Option<GoalId>, base: Option<&'a crate::world::Goal>) -> Self {
        let kind = base.map(|g| &g.state);
        #[cfg(test)]
        let kind = kind.or_else(|| world.goals().kind_state(_goal));
        Self { world, base, kind, attempts: base.map_or(0, |g| g.path_attempts) }
    }

    /// Checksum handlers only read the held identities. Use the same defaults as
    /// the action bodies when an order is between allocation and initialization.
    pub(super) fn checksum(self) -> i64 {
        use super::rust_goal::Held;
        use super::{build, calamity, explore, gather, load, location, patrol, unload};
        use crate::world::GoalKind;
        let id = |held: Held| match held {
            Held::Object(handle) => {
                crate::world::UnitView::from_world_handle(self.world, handle).expect("a unit handle").id()
            }
            _ => 0,
        };
        match (self.base.map(|g| g.kind), self.kind) {
            (Some(EEUnitGoalKind::kGoalLocation), Some(GoalKind::Location(value))) => location::checksum_of(*value),
            (Some(EEUnitGoalKind::kGoalLocation), _) => location::checksum_of(Default::default()),
            (Some(EEUnitGoalKind::kGoalBuildRepair), _) => build::BuildIdentity::read(self).checksum(),
            (Some(EEUnitGoalKind::kGoalPatrol), _) => patrol::checksum_in(self),
            (Some(EEUnitGoalKind::kGoalGather), Some(GoalKind::Gather(value))) => gather::checksum_of(*value, id),
            (Some(EEUnitGoalKind::kGoalGather), _) => gather::checksum_of(gather::Gather::empty(), id),
            (Some(EEUnitGoalKind::kGoalCastCalamity), Some(GoalKind::Calamity(value))) => {
                calamity::checksum_of(*value, id)
            }
            (Some(EEUnitGoalKind::kGoalCastCalamity), _) => calamity::checksum_of(calamity::EMPTY, id),
            (Some(EEUnitGoalKind::kGoalExplore), Some(GoalKind::Explore(value))) => value.checksum(),
            (Some(EEUnitGoalKind::kGoalExplore), _) => explore::Explore::default().checksum(),
            (Some(EEUnitGoalKind::kGoalUnloadTransport), Some(GoalKind::Unload(value))) => {
                unload::checksum_of(*value, id)
            }
            (Some(EEUnitGoalKind::kGoalUnloadTransport), _) => unload::checksum_of(unload::EMPTY, id),
            (
                Some(EEUnitGoalKind::kGoalLoadTransport | EEUnitGoalKind::kGoalLoadGarrison),
                Some(GoalKind::Load(value)),
            ) => load::checksum_of(value, id),
            (Some(kind @ (EEUnitGoalKind::kGoalLoadTransport | EEUnitGoalKind::kGoalLoadGarrison)), _) => {
                load::checksum_of(&load::Load::empty(kind), id)
            }
            _ => crate::combat::goal_dispatch::checksum_in(self),
        }
    }

    fn order(self) -> GoalOrder {
        GoalOrder {
            base: self.base.map(snapshot),
            body: self.kind.map(super::rust_goal::BodySnapshot::from_state).unwrap_or_default(),
        }
    }

    pub(super) fn prepare(self, goal: Option<GoalId>, action: GoalAction) -> (Option<EEUnitGoalKind>, u32, GoalCall) {
        self.prepare_targeted(goal, action, None)
    }

    /// A trigger can supply its actor and event alongside the linked record.
    /// Other callers may only know the targets when invoking the prepared call.
    fn prepare_targeted(
        self,
        goal: Option<GoalId>,
        action: GoalAction,
        args: Option<GoalArgs>,
    ) -> (Option<EEUnitGoalKind>, u32, GoalCall) {
        use super::build::BuildIdentity;
        let (kind, id) = self.base.map_or((None, 0), |g| (Some(g.kind), g.id));
        #[cfg(test)]
        if !self.world.goals().executes_orders() {
            return (kind, id, GoalCall { goal, action, dispatch: self.order().dispatch(action) });
        }
        if let Some(answer) = crate::combat::goal_dispatch::prepare_read(self, action, args) {
            return (kind, id, GoalCall { goal, action, dispatch: Dispatch::Combat(answer) });
        }
        let dispatch = match (kind, action, args) {
            (
                Some(EEUnitGoalKind::kGoalCastCalamity),
                GoalAction::Evaluate,
                Some(GoalArgs::Event(Some(unit), event)),
            ) => Dispatch::CastCondition(super::calamity::CastCondition::read(self, unit, event.into())),
            #[cfg(not(test))]
            (
                Some(EEUnitGoalKind::kGoalBuildRepair),
                GoalAction::Evaluate,
                Some(GoalArgs::Event(Some(worker), event)),
            ) if event == EEUnitTriggerID::kTriggerBuildingRepaired => {
                Dispatch::Completion(super::build::BuildingCheck::read(self, worker))
            }
            (Some(EEUnitGoalKind::kGoalBuildRepair), GoalAction::Checksum, _) => {
                Dispatch::Checksum(BuildIdentity::read(self).checksum())
            }
            (Some(EEUnitGoalKind::kGoalBuildRepair), GoalAction::Dump, _) => {
                Dispatch::BuildDump(BuildIdentity::read(self))
            }
            (Some(EEUnitGoalKind::kGoalPatrol), GoalAction::Checksum, _) => {
                Dispatch::Checksum(super::patrol::checksum_in(self))
            }
            _ => self.order().dispatch(action),
        };
        (kind, id, GoalCall { goal, action, dispatch })
    }
}

pub(crate) fn read_goal<R>(
    _owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    read: impl FnOnce(GoalRecord<'_>) -> R,
    sim_world: &crate::World,
) -> R {
    read(GoalRecord::in_world(sim_world, goal))
}

/// Copy the base flags and fixed fields from the same generation. A caller
/// crossing a host callback must refresh this snapshot. Passenger manifests
/// and exploration sets are never copied for base or movement queries.
#[derive(Default)]
pub(super) struct GoalOrder {
    pub base: Option<GoalBaseSnapshot>,
    pub body: crate::units::rust_goal::BodySnapshot,
}

impl GoalOrder {
    pub(super) fn read_for(
        owner: &dyn crate::world::game_hooks::GameWorld,
        goal: impl Into<Option<GoalId>>,
        sim_world: &crate::World,
    ) -> Self {
        read_goal(owner, goal, |record| record.order(), sim_world)
    }

    fn from_record(record: &crate::world::Goal) -> Self {
        Self { base: Some(snapshot(record)), body: crate::units::rust_goal::BodySnapshot::from_state(&record.state) }
    }

    #[inline]
    pub(super) fn read_in(goals: &Goals, goal: impl Into<Option<GoalId>>) -> Self {
        let goal = goal.into();
        if let Some(record) = goals.get(goal) {
            return Self::from_record(record);
        }
        // Standalone replay goals can have a body without an arena record.
        #[cfg(test)]
        if let Some(state) = goals.kind_state(goal) {
            return Self { base: None, body: crate::units::rust_goal::BodySnapshot::from_state(state) };
        }
        Self::default()
    }

    pub(super) fn auto_waypoint(&self) -> Option<bool> {
        self.base.filter(|b| b.kind == EEUnitGoalKind::kGoalLocation).map(|_| self.body.location().auto_waypoint)
    }
}

/// Returns a copy of a live goal's base fields, if present.
#[inline]
#[cfg(test)]
pub fn goal_base(goal: impl Into<Option<GoalId>>, sim_world: &crate::World) -> Option<GoalBaseSnapshot> {
    let goal = goal.into();
    goal?;
    GoalOrder::read_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world).base
}

/// Allocates a new goal in `w` stamped with `time`.
pub fn goal_new_in(w: &mut World, kind: EEUnitGoalKind, arg: bool, time: u32) -> GoalId {
    w.goals_mut().alloc(kind, arg, time)
}

/// `EEUnitGoal(inKind, inArg)` (0x23c375): an active, idle goal of `kind` with the next id, stamped with the game
/// time, its kind's state not made yet (the kinds' `NEW_*` operations make it). Its generational handle.
#[cfg(test)]
pub fn goal_new(kind: EEUnitGoalKind, arg: bool, sim_world: &mut crate::World) -> GoalId {
    goal_new_for(crate::units::rust_goal::TEST_GOAL_OWNER, kind, arg, sim_world)
}

pub fn goal_new_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    kind: EEUnitGoalKind,
    arg: bool,
    sim_world: &mut crate::World,
) -> GoalId {
    GoalSeed::Bare(kind).allocate_for(owner, arg, sim_world).expect("a resolved goal needs no targets")
}

/// Constructors with no external callbacks initialize the arena record at
/// allocation. The others need an address before they can acquire references.
pub(crate) enum GoalSeed {
    Attack { attacker: Option<UnitHandle>, target: Option<UnitHandle>, convert: bool },
    Heal(Option<UnitHandle>),
    Build { player: Option<PlayerHandle>, target: Option<UnitHandle> },
    BuildByWorker { worker: UnitHandle, target: UnitHandle },
    Cast(super::calamity::Cast),
    Gather { resource: Option<UnitHandle>, storage: Option<UnitHandle> },
    Bare(EEUnitGoalKind),
    Ground([f32; 3]),
    Location(crate::units::location::EeUnitsLocationGoal),
    Explore,
    ScoutFish,
    Patrol,
    PatrolRoute { group: Option<PatrolGroupId>, target: Option<UnitHandle> },
    TownPatrol(PatrolGroupId),
    CopyPatrol(super::patrol::Patrol),
    Saved(EEUnitGoalKind),
}

impl GoalSeed {
    pub(crate) fn insert_in(self, world: &mut World, arg: bool) -> Option<GoalId> {
        use crate::world::GoalKind;
        let loading = matches!(self, Self::Saved(_));
        let (kind, state) = match self {
            Self::Bare(kind) => (kind, GoalKind::Empty),
            Self::Attack { attacker, target, convert } => {
                let goal = Self::Bare(EEUnitGoalKind::kGoalAttackUnit).insert_in(world, arg)?;
                #[cfg(test)]
                if !world.goals().executes_orders() {
                    return Some(goal);
                }
                crate::combat::goal_attack::create_in(world, goal, attacker, target, convert);
                return Some(goal);
            }
            Self::BuildByWorker { worker, target } => {
                let player = super::rec::unit_in(world, worker).and_then(|u| world.player_key(u.rts.player?));
                return Self::Build { player, target: Some(target) }.insert_in(world, arg);
            }
            Self::Build { player, target } => {
                let goal = Self::Bare(EEUnitGoalKind::kGoalBuildRepair).insert_in(world, arg)?;
                #[cfg(test)]
                if !world.goals().executes_orders() {
                    return Some(goal);
                }
                GoalLinks::Build(super::build::BuildSite { player, target }).install(world, goal);
                return Some(goal);
            }
            Self::Cast(order) => {
                let goal = Self::Bare(EEUnitGoalKind::kGoalCastCalamity).insert_in(world, arg)?;
                #[cfg(test)]
                if !world.goals().executes_orders() {
                    return Some(goal);
                }
                GoalLinks::Cast(order).install(world, goal);
                return Some(goal);
            }
            Self::Heal(patient) => {
                let goal = Self::Bare(EEUnitGoalKind::kGoalHealUnit).insert_in(world, arg)?;
                #[cfg(test)]
                if !world.goals().executes_orders() {
                    return Some(goal);
                }
                crate::combat::goal_heal::create_in(world, goal, patient);
                return Some(goal);
            }
            Self::TownPatrol(group) => {
                let target = world.patrol_groups().get(group).and_then(|r| r.points().last().copied());
                return Self::PatrolRoute { group: Some(group), target }.insert_in(world, arg);
            }
            Self::CopyPatrol(patrol) => {
                let group = patrol.group_handle();
                let target = group
                    .and_then(|group| world.patrol_groups().get(group))
                    .and_then(|route| route.adjacent_to(world.units(), patrol.target_handle(), false));
                return Self::PatrolRoute { group, target }.insert_in(world, arg);
            }
            Self::PatrolRoute { group, target } => {
                let goal = Self::Bare(EEUnitGoalKind::kGoalPatrol).insert_in(world, arg)?;
                #[cfg(test)]
                if !world.goals().executes_orders() {
                    return Some(goal);
                }
                super::patrol::install_in(world, goal, group, target);
                return Some(goal);
            }
            Self::Gather { resource, storage } => {
                let goal = Self::Bare(EEUnitGoalKind::kGoalGather).insert_in(world, arg)?;
                #[cfg(test)]
                if !world.goals().executes_orders() {
                    return Some(goal);
                }
                super::gather::NewGather { goal, resource, storage }.prepare_in(world);
                return Some(goal);
            }
            Self::Ground(point) => (
                EEUnitGoalKind::kGoalAttackGround,
                GoalKind::AttackGround(crate::combat::goal_objects::GroundGoal { target: point.map(f32::to_bits) }),
            ),
            Self::Location(record) => (EEUnitGoalKind::kGoalLocation, GoalKind::Location(record)),
            Self::Explore => (EEUnitGoalKind::kGoalExplore, GoalKind::Explore(Default::default())),
            Self::ScoutFish => (EEUnitGoalKind::kGoalExplore, GoalKind::Explore(super::explore::Explore::for_fish())),
            #[cfg(test)]
            Self::Patrol | Self::Saved(EEUnitGoalKind::kGoalPatrol) if !world.goals().executes_orders() => {
                (EEUnitGoalKind::kGoalPatrol, GoalKind::Empty)
            }
            Self::Patrol => {
                (EEUnitGoalKind::kGoalPatrol, crate::units::goal_calls::empty_goal(world, EEUnitGoalKind::kGoalPatrol))
            }
            Self::Saved(kind) => (kind, crate::units::goal_calls::empty_goal(world, kind)),
        };
        let time = world.game_time_ms();
        let goal = goal_new_in(world, kind, arg, time);
        let goals = world.goals_mut();
        #[cfg(test)]
        let state = if goals.executes_orders() { state } else { GoalKind::Empty };
        if !matches!(state, GoalKind::Empty) {
            goals.set_kind_state(goal, state);
        }
        if loading {
            goals.return_load_id(goal);
        }
        Some(goal)
    }
}

/// Prepare a mutation in one borrow. Only owned data may escape, so
/// constructors and reference releases can safely re-enter the same arena.
pub(crate) trait GoalMutation: Sized {
    type Pending;
    fn prepare_in(self, world: &mut World) -> Self::Pending;

    fn commit_for(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> Self::Pending {
        owner.update_in(sim_world, |world| self.prepare_in(world))
    }
}

impl GoalSeed {
    pub(crate) fn allocate_for(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        arg: bool,
        sim_world: &mut crate::World,
    ) -> Option<GoalId> {
        super::goal_spec::make_from(owner, super::goal_spec::Order::Seed(self, arg), sim_world)
    }
}

/// Installing and repairing these links only acquires references. The
/// same world resolves saved IDs, accepts each holder, and receives the body.
pub(super) enum GoalLinks {
    Build(super::build::BuildSite),
    Cast(super::calamity::Cast),
    SavedBuild { major: u32, minor: u32 },
    SavedCast,
    SavedHeal,
    SavedLoad(EEUnitGoalKind),
    SavedPatrol,
    SavedUnload { snapshot: Option<super::unload::Unload>, version: super::dop_repair::Version },
}
impl GoalLinks {
    /// Resume the queue walk in the same borrow for orders that only
    /// resolve IDs and retain links. Leave all callback-capable bodies to
    /// normal goal dispatch, including gather's missing-resource creation.
    pub(super) fn repair_queued(
        world: &mut World,
        goal: impl Into<Option<GoalId>>,
        version: super::dop_repair::Version,
    ) -> Option<i32> {
        #[cfg(test)]
        if !world.goals().executes_orders() {
            return None;
        }
        let goal = goal.into()?;
        let links = match world.goals().get(goal)?.kind {
            EEUnitGoalKind::kGoalBuildRepair => Self::SavedBuild { major: version.major, minor: version.minor },
            EEUnitGoalKind::kGoalCastCalamity => Self::SavedCast,
            EEUnitGoalKind::kGoalHealUnit => Self::SavedHeal,
            EEUnitGoalKind::kGoalPatrol => Self::SavedPatrol,
            EEUnitGoalKind::kGoalUnloadTransport => Self::SavedUnload { snapshot: None, version },
            kind @ (EEUnitGoalKind::kGoalLoadTransport | EEUnitGoalKind::kGoalLoadGarrison) => Self::SavedLoad(kind),
            _ => return None,
        };
        Some(links.install(world, goal))
    }
    fn install(self, world: &mut World, goal: GoalId) -> i32 {
        match self {
            Self::Build(site) => super::build::install(world, goal, site),
            Self::Cast(cast) => cast.install(world, goal),
            Self::SavedBuild { major, minor } => return super::build::restore(world, goal, (major, minor)),
            Self::SavedCast => return super::calamity::restore(world, goal),
            Self::SavedHeal => return crate::combat::goal_heal::restore_in(world, goal),
            Self::SavedPatrol => return super::patrol::restore(world, goal),
            Self::SavedUnload { snapshot, version } => return super::unload::restore(world, goal, snapshot, version),
            Self::SavedLoad(kind) => return super::load::ManifestKey { goal, kind }.prepare_in(world),
        }
        0
    }
    pub(super) fn run(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        goal: GoalId,
        sim_world: &mut crate::World,
    ) -> i32 {
        (goal, self).commit_for(owner, sim_world)
    }
}
impl GoalMutation for (GoalId, GoalLinks) {
    type Pending = i32;
    fn prepare_in(self, world: &mut World) -> i32 {
        self.1.install(world, self.0)
    }
}

pub(super) fn retain_saved(world: &mut World, id: u32, lookup: super::ffi::UnitLookup) -> Option<UnitHandle> {
    let handle = lookup.resolve_in(world, id);
    super::step::UnitStep::for_tick(world, handle).retain();
    handle
}

impl GoalMutation for (Option<GoalId>, GoalUpdate) {
    type Pending = GoalEffect;
    fn prepare_in(self, world: &mut World) -> Self::Pending {
        let (goal, update) = self;
        #[cfg(test)]
        if !world.goals().executes_orders() {
            let update = if matches!(update, GoalUpdate::Delete) { GoalUpdate::FreeSlot } else { update };
            return update.apply_in(world.goals_mut(), goal);
        }
        let deleting = matches!(update, GoalUpdate::Delete);
        let effect = update.apply_in(world.goals_mut(), goal);
        // A build goal owns one reference. Uncount and drop it before
        // yielding, keeping only a final unit teardown outside the borrow.
        let GoalEffect::Detached(crate::world::GoalKind::Build(build)) = effect else { return effect };
        if let Some(release) = build.release_in(world) {
            return GoalEffect::Final(release);
        }
        if deleting {
            dealloc_in(world, goal);
        }
        GoalEffect::Done
    }
}

/// The typed calls of a file the goals make ([`ee_base::fs::GameFile`]; a test file in the tests).
pub trait GoalFile {
    fn is_open(&mut self) -> bool;
    fn write_u32(&mut self, v: u32) -> i32;
    fn write_i32(&mut self, v: i32) -> i32;
    fn write_f32(&mut self, v: f32) -> i32;
    fn write_bool(&mut self, v: bool) -> i32;
    fn read_u32(&mut self, v: &mut u32) -> i32;
    fn read_i32(&mut self, v: &mut i32) -> i32;
    fn read_f32(&mut self, v: &mut f32) -> i32;
    fn read_bool(&mut self, v: &mut bool) -> i32;
}

impl GoalFile for std::cell::RefMut<'_, ee_base::fs::GameFile> {
    fn is_open(&mut self) -> bool {
        ee_base::fs::GameFile::is_open(self)
    }
    fn write_u32(&mut self, v: u32) -> i32 {
        ee_base::fs::FsWrite::write_u32(&mut **self, v).code()
    }
    fn write_i32(&mut self, v: i32) -> i32 {
        ee_base::fs::FsWrite::write_i32(&mut **self, v).code()
    }
    fn write_f32(&mut self, v: f32) -> i32 {
        ee_base::fs::FsWrite::write_f32(&mut **self, v).code()
    }
    fn write_bool(&mut self, v: bool) -> i32 {
        ee_base::fs::FsWrite::write_bool(&mut **self, v).code()
    }
    fn read_u32(&mut self, v: &mut u32) -> i32 {
        ee_base::fs::FsFile::read_u32(&mut **self).store_in(v)
    }
    fn read_i32(&mut self, v: &mut i32) -> i32 {
        ee_base::fs::FsFile::read_i32(&mut **self).store_in(v)
    }
    fn read_f32(&mut self, v: &mut f32) -> i32 {
        ee_base::fs::FsFile::read_f32(&mut **self).store_in(v)
    }
    fn read_bool(&mut self, v: &mut bool) -> i32 {
        ee_base::fs::FsFile::read_bool(&mut **self).store_in(v)
    }
}

/// Resolve and retain the transport while allocating its goal. Empty
/// transports have no class callbacks, so all their state is installed here.
pub(super) struct UnloadOrder<U> {
    pub transport: U,
    pub arg: bool,
    pub tile: [i32; 2],
}

impl<U: super::unit_queries::UnitAddress> GoalMutation for UnloadOrder<U> {
    type Pending = (GoalId, Option<super::unload::Unload>);

    fn prepare_in(self, world: &mut World) -> Self::Pending {
        let transport = self.transport.handle(world);
        let goal = GoalSeed::Bare(EEUnitGoalKind::kGoalUnloadTransport)
            .insert_in(world, self.arg)
            .expect("an unload order has a resolved transport");
        #[cfg(test)]
        if !world.goals().executes_orders() {
            return (goal, None);
        }
        // An order whose carrier is gone keeps the empty goal.
        let Some(transport) = transport else { return (goal, None) };
        (goal, super::unload::prepare_in(world, (goal, transport), self.tile))
    }
}

pub(super) fn initialize_for_owner(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: GoalId,
    kind: EEUnitGoalKind,
    action: GoalAction,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    if !sim_world.goals().executes_orders() {
        return;
    }
    let host = EeUnitsGoalHost::default();
    crate::units::rust_goal::run_goal_in(owner, (action, Some(kind)), Some(goal), args, io, &host, sim_world);
}

enum Dispatch {
    #[cfg(not(test))]
    Completion(super::build::BuildingCheck),
    CastCondition(super::calamity::CastCondition),
    Combat(crate::combat::goal_dispatch::CombatRead),
    Checksum(i64),
    BuildDump(super::build::BuildIdentity),
    Manifest(crate::units::load::ManifestRead, std::sync::Arc<crate::units::load::Load>),
    Unload(crate::units::unload::Unload),
    Explore(crate::units::explore::ExploreRead),
    Kind(Option<EEUnitGoalKind>),
    Build(crate::units::build::BuildRead, crate::units::build::Build),
    Patrol(crate::units::patrol::PatrolRead, crate::units::patrol::Patrol),
    Calamity(crate::units::calamity::CastRead, crate::units::calamity::Cast),
    Archive(EEUnitGoalKind, crate::units::rust_goal::GoalBase),
    Gather(crate::units::gather::GatherRead, crate::units::gather::Gather),
    Location(crate::units::location::LocationRead, crate::units::location::EeUnitsLocationGoal),
}

fn resolve_dispatch(record: Option<&crate::world::Goal>, action: GoalAction) -> Dispatch {
    record.map(GoalOrder::from_record).unwrap_or_default().dispatch(action)
}

impl GoalOrder {
    fn dispatch(self, action: GoalAction) -> Dispatch {
        use crate::units::rust_goal::BodySnapshot;
        let Some(record) = self.base else { return Dispatch::Kind(None) };
        if matches!(action, GoalAction::Save | GoalAction::Load) {
            return Dispatch::Archive(record.kind, record.into());
        }
        match (record.kind, self.body) {
            (EEUnitGoalKind::kGoalBuildRepair, BodySnapshot::Build(b)) => {
                if let Some(read) = crate::units::build::BuildRead::for_action(action) {
                    return Dispatch::Build(read, b);
                }
            }
            (EEUnitGoalKind::kGoalPatrol, BodySnapshot::Patrol(p)) => {
                if let Some(read) = crate::units::patrol::PatrolRead::for_action(action) {
                    return Dispatch::Patrol(read, p);
                }
            }
            (EEUnitGoalKind::kGoalCastCalamity, BodySnapshot::Calamity(c)) => {
                if let Some(read) = crate::units::calamity::CastRead::for_action(action) {
                    return Dispatch::Calamity(read, c);
                }
            }
            (EEUnitGoalKind::kGoalGather, BodySnapshot::Gather(g)) => {
                if let Some(read) = crate::units::gather::GatherRead::for_action(action) {
                    return Dispatch::Gather(read, g);
                }
            }
            (EEUnitGoalKind::kGoalLocation, BodySnapshot::Location(l)) => {
                if let Some(read) = crate::units::location::LocationRead::for_action(action) {
                    return Dispatch::Location(read, l);
                }
            }
            (EEUnitGoalKind::kGoalUnloadTransport, BodySnapshot::Unload(u))
                if matches!(
                    action,
                    GoalAction::Clone
                        | GoalAction::Checksum
                        | GoalAction::Dump
                        | GoalAction::DebugLine
                        | GoalAction::Location
                        | GoalAction::Destination
                        | GoalAction::Start
                        | GoalAction::Repair
                        | GoalAction::Evaluate
                        | GoalAction::ReplaceUnit
                        | GoalAction::Suits
                        | GoalAction::UnloadSetTransport
                        | GoalAction::UnloadCanUnload
                ) =>
            {
                return Dispatch::Unload(u);
            }
            (EEUnitGoalKind::kGoalLoadTransport | EEUnitGoalKind::kGoalLoadGarrison, BodySnapshot::Load(l)) => {
                if let Some(read) = crate::units::load::ManifestRead::for_action(action) {
                    return Dispatch::Manifest(read, l);
                }
            }
            (EEUnitGoalKind::kGoalExplore, BodySnapshot::Explore(search)) => {
                if let Some(read) = search.prepare(action) {
                    return Dispatch::Explore(read);
                }
            }
            _ => {}
        }
        Dispatch::Kind(Some(record.kind))
    }
}

/// A goal's answer to a trigger when its record and the units it names hold it: no search, no recorded query and no
/// change to the world. `None` leaves the trigger to [`GoalAction::Evaluate`], which gives the same answers.
fn known_answer(
    world: &World,
    goal: &crate::world::Goal,
    unit: &crate::world::Unit,
    event: EEUnitTriggerID,
) -> Option<bool> {
    use super::rust_goal::base_condition;
    use crate::world::GoalKind;
    #[cfg(test)]
    if !world.goals().executes_orders() {
        return None;
    }
    match (goal.kind, &goal.state) {
        (EEUnitGoalKind::kGoalGather, GoalKind::Gather(gather)) => gather.known_answer(world, unit, event),
        (EEUnitGoalKind::kGoalLocation, GoalKind::Location(location)) => location.known_answer(event),
        (EEUnitGoalKind::kGoalPatrol, _) => Some(base_condition(event)),
        (EEUnitGoalKind::kGoalBuildRepair, _) if !super::build::is_site_trigger(event) => Some(base_condition(event)),
        // The combat conditions are recorded.
        (kind, _) if !world.shared.recording.active() => crate::combat::goals::known_answer(kind, event),
        _ => None,
    }
}

/// Keep the saved goal identity even when its generation has expired. Callers
/// take only owned condition fields or a prepared operation out of the borrow.
pub(super) struct GoalLink<'w> {
    world: &'w World,
    pub id: Option<GoalId>,
    pub record: Option<&'w crate::world::Goal>,
}

impl<'w> GoalLink<'w> {
    pub(super) fn read(world: &'w World, id: Option<GoalId>) -> Self {
        Self { world, id, record: id.and_then(|id| world.goals().get(id)) }
    }

    pub(super) fn is_kind(&self, kind: crate::unit_ids::EEUnitGoalKind) -> bool {
        self.record.is_some_and(|record| record.kind == kind)
    }

    /// GatherFields returns the held object directly from the linked record.
    pub(super) fn gather_resource(&self) -> Option<UnitHandle> {
        match self.record.map(|g| &g.state) {
            Some(crate::world::GoalKind::Gather(gather)) => gather.handles().0,
            _ => None,
        }
    }

    /// LocationRead::Location copies these coordinates without a handler.
    /// Other kinds (including inherited movement fields) keep their own
    /// location dispatch and can re-enter the simulation.
    pub(super) fn stored_location(&self) -> Option<[f32; 3]> {
        let record = self.record?;
        match (record.kind, &record.state) {
            (EEUnitGoalKind::kGoalLocation, crate::world::GoalKind::Location(location)) => Some(location.location),
            _ => None,
        }
    }

    pub(super) fn movement(&self) -> Option<crate::units::location::EeUnitsLocationGoal> {
        self.record.and_then(crate::units::location::movement_of)
    }

    /// The goal's answer to a trigger of `unit`, or the call that finds it.
    pub(super) fn evaluate(
        &self,
        unit: &crate::world::Unit,
        event: EEUnitTriggerID,
    ) -> super::cls_condition::GoalTrigger {
        use super::cls_condition::GoalTrigger;
        if let Some(answer) = self.record.and_then(|goal| known_answer(self.world, goal, unit, event)) {
            return GoalTrigger::Answered(answer);
        }
        let args = GoalArgs::Event(unit.key(), event);
        let record = GoalRecord::from_base(self.world, self.id, self.record);
        GoalTrigger::Call(record.prepare_targeted(self.id, GoalAction::Evaluate, Some(args)).2)
    }

    pub(super) fn prepare(&self, action: GoalAction) -> GoalCall {
        GoalRecord::from_base(self.world, self.id, self.record).prepare(self.id, action).2
    }
}

impl crate::units::step::UnitStep<'_> {
    pub(super) fn current_goal_call(self, action: GoalAction) -> GoalCall {
        let goal = self.key.and_then(|id| self.world.units().get(id)).and_then(|unit| unit.complex.goal_state);
        GoalLink::read(self.world, goal).prepare(action)
    }
}

pub(super) fn detach_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    sim_world: &mut crate::World,
) -> Option<crate::world::GoalKind> {
    match GoalUpdate::Detach.apply_for(owner, goal, sim_world) {
        GoalEffect::Detached(state) => Some(state),
        GoalEffect::Final(release) => {
            #[cfg(not(test))]
            release.finish(owner, sim_world);
            #[cfg(test)]
            let _ = release;
            None
        }
        GoalEffect::Done => None,
        _ => unreachable!("state removal cannot dispatch another destructor"),
    }
}

/// A detached reference owner stays alive until its callbacks return. Empty
/// non-combat goals have no reference to release. Combat destructors can
/// inspect live state, even when their specific body has not been installed.
pub(super) fn retire_in(goals: &mut Goals, goal: impl Into<Option<GoalId>>) -> GoalEffect {
    let goal = goal.into();
    use crate::world::GoalKind;
    let Some(record) = goals.get_mut(goal) else {
        return GoalEffect::Done;
    };
    match (record.kind, &record.state) {
        (EEUnitGoalKind::kGoalLocation | EEUnitGoalKind::kGoalExplore, _)
        | (
            EEUnitGoalKind::kGoalBuildRepair
            | EEUnitGoalKind::kGoalLoadGarrison
            | EEUnitGoalKind::kGoalLoadTransport
            | EEUnitGoalKind::kGoalUnloadTransport
            | EEUnitGoalKind::kGoalCastCalamity
            | EEUnitGoalKind::kGoalGather
            | EEUnitGoalKind::kGoalPatrol,
            GoalKind::Empty,
        ) => {
            goals.remove(goal);
            GoalEffect::Done
        }
        (EEUnitGoalKind::kGoalBuildRepair, GoalKind::Build(_))
        | (EEUnitGoalKind::kGoalLoadGarrison | EEUnitGoalKind::kGoalLoadTransport, GoalKind::Load(_))
        | (EEUnitGoalKind::kGoalUnloadTransport, GoalKind::Unload(_))
        | (EEUnitGoalKind::kGoalCastCalamity, GoalKind::Calamity(_))
        | (EEUnitGoalKind::kGoalGather, GoalKind::Gather(_))
        | (EEUnitGoalKind::kGoalPatrol, GoalKind::Patrol(_)) => GoalEffect::Detached(std::mem::take(&mut record.state)),
        (kind, _) => GoalEffect::Destroy(kind),
    }
}

pub fn goal_delete_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    sim_world: &mut crate::World,
) {
    let Some(goal) = goal.into() else { return };
    let effect = GoalUpdate::Delete.apply_for(owner, goal, sim_world);
    if let Some(pending) = PendingDelete::from_effect(goal, effect) {
        let released = pending.release(owner, sim_world);
        GoalUpdate::FreeSlot.apply_for(owner, released, sim_world);
    }
}

/// A reference release or combat destructor must run while the goal's
/// base is still visible, after releasing the world borrow.
pub(super) struct PendingDelete {
    goal: GoalId,
    effect: GoalEffect,
}

impl PendingDelete {
    pub(super) fn prepare(world: &mut World, goal: impl Into<Option<GoalId>>) -> Option<Self> {
        let goal = goal.into()?;
        Self::from_effect(goal, (Some(goal), GoalUpdate::Delete).prepare_in(world))
    }

    fn from_effect(goal: GoalId, effect: GoalEffect) -> Option<Self> {
        match effect {
            GoalEffect::Done => None,
            _ => Some(Self { goal, effect }),
        }
    }

    /// Return the exact generation to retire in the next borrowed phase.
    /// The destructor may already have freed it and reused the slot.
    #[must_use]
    pub(super) fn release(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> GoalId {
        use crate::units::rust_goal::{run_goal_in, OpHost};
        use crate::world::GoalKind;
        let Self { goal, effect } = self;
        let host = EeUnitsGoalHost::default();
        match effect {
            GoalEffect::Done => unreachable!("completed deletions have no callback"),
            GoalEffect::Detached(state) => {
                let mut h = OpHost::with_owner(&host, owner);
                match state {
                    GoalKind::Gather(g) => crate::units::gather::release(g, &mut h, sim_world),
                    GoalKind::Load(l) => crate::units::load::release(&l, &mut h, sim_world),
                    GoalKind::Unload(u) => crate::units::unload::release(u, &mut h, sim_world),
                    GoalKind::Calamity(c) => crate::units::calamity::release(c, &mut h, sim_world),
                    GoalKind::Patrol(p) => crate::units::patrol::release(p, &mut h, sim_world),
                    _ => unreachable!("only detached reference owners enter release"),
                }
            }
            GoalEffect::Final(release) => {
                #[cfg(not(test))]
                release.finish(owner, sim_world);
                #[cfg(test)]
                let _ = release;
            }
            GoalEffect::Destroy(kind) => {
                run_goal_in(
                    owner,
                    (GoalAction::Destroy, Some(kind)),
                    Some(goal),
                    GoalArgs::None,
                    &mut EeUnitsGoalIo::default(),
                    &host,
                    sim_world,
                );
            }
            _ => unreachable!("goal retirement cannot edit a manifest or restore the base"),
        }
        goal
    }
}

/// Orders that retain references without callbacks can be copied during
/// allocation. Exploration starts a fresh search, whereas movement preserves
/// all location flags (including formation and automatic waypoint).
fn copy_seed(record: &crate::world::Goal) -> Option<GoalSeed> {
    use crate::world::GoalKind;
    match (record.kind, &record.state) {
        (EEUnitGoalKind::kGoalLocation, GoalKind::Location(l)) => Some(GoalSeed::Location(*l)),
        (EEUnitGoalKind::kGoalExplore, GoalKind::Explore(search)) if search.fishing => Some(GoalSeed::ScoutFish),
        (EEUnitGoalKind::kGoalExplore, _) => Some(GoalSeed::Explore),
        (EEUnitGoalKind::kGoalPatrol, GoalKind::Patrol(p)) => Some(GoalSeed::CopyPatrol(*p)),
        _ => None,
    }
}

/// Clone `goal` in `owner` with its original construction argument.
pub fn clone_goal_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    sim_world: &mut crate::World,
) -> Option<GoalId> {
    clone_order_for_owner(owner, goal, false, None, sim_world).0
}

pub fn clone_unit_order_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    sim_world: &mut crate::World,
) -> Option<GoalId> {
    clone_order_for_owner(owner, goal, true, None, sim_world).0
}

struct CloneOrder {
    goal: Option<GoalId>,
    dispatch_missing: bool,
}

enum PreparedClone {
    Copied(GoalId),
    Unload(GoalId, super::unload::Unload),
    Dispatch(Dispatch, bool),
}

impl CloneOrder {
    fn prepare_in(self, world: &mut World) -> Option<PreparedClone> {
        #[cfg(test)]
        if !world.goals().executes_orders() {
            return None;
        }
        let record = world.goals().get(self.goal);
        if record.is_none() && !self.dispatch_missing {
            return None;
        }
        let arg = record.is_some_and(|r| r.b1c);
        if let Some(copy) =
            record.and_then(|r| crate::combat::goal_dispatch::CombatCopy::for_kind(r.kind, self.goal, arg))
        {
            return Some(PreparedClone::Copied(copy.prepare_in(world)));
        }
        if let Some(seed) = record.and_then(copy_seed) {
            return seed.insert_in(world, arg).map(PreparedClone::Copied);
        }
        if let Some(crate::world::GoalKind::Unload(order)) =
            record.filter(|r| r.kind == EEUnitGoalKind::kGoalUnloadTransport).map(|r| &r.state)
        {
            let (copy, pending) =
                UnloadOrder { transport: order.transport(), arg, tile: order.destination().into() }.prepare_in(world);
            return Some(match pending {
                Some(search) => PreparedClone::Unload(copy, search),
                None => PreparedClone::Copied(copy),
            });
        }
        // Copy dispatch data before the reference-owning constructor can run.
        Some(PreparedClone::Dispatch(resolve_dispatch(record, GoalAction::Clone), arg))
    }
}

/// Sample the destination before cloning can call a constructor that
/// changes the queue. Ordinary clones have no destination to inspect.
impl GoalMutation for (CloneOrder, Option<(UnitHandle, usize)>) {
    type Pending = (Option<PreparedClone>, bool);
    fn prepare_in(self, world: &mut World) -> Self::Pending {
        let (order, queue) = self;
        let append = queue.is_some_and(|(unit, index)| {
            super::goals::with_queue_in(world, unit, index, |q| q.goals.first().copied().unwrap_or(None).is_some())
                .unwrap_or(false)
        });
        (order.prepare_in(world), append)
    }
}

pub(super) fn clone_order_for_owner(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    dispatch_missing: bool,
    queue: Option<(UnitHandle, usize)>,
    sim_world: &mut crate::World,
) -> (Option<GoalId>, bool) {
    let goal = goal.into();
    let (prepared, append) = (CloneOrder { goal, dispatch_missing }, queue).commit_for(owner, sim_world);
    let copy = match prepared {
        Some(PreparedClone::Copied(copy)) => Some(copy),
        Some(PreparedClone::Unload(copy, search)) => {
            search.finish_placement(owner, copy, sim_world);
            Some(copy)
        }
        Some(PreparedClone::Dispatch(dispatch, arg)) => {
            let mut io = EeUnitsGoalIo::default();
            GoalCall { goal, action: GoalAction::Clone, dispatch }.run_in(
                owner,
                GoalArgs::Copy(arg),
                &mut io,
                &EeUnitsGoalHost::default(),
                sim_world,
            );
            io.goal
        }
        None => None,
    };
    (copy, append)
}

pub use crate::units::gather::{gather_units, gather_units_in};

/// Deletes `goal` in `owner`: its kind's destroy, then the object.
pub(crate) use goal_delete_in as delete_goal_in;

/// Frees the goal object `goal` in `w` without its destroy.
pub fn dealloc_in(w: &mut World, goal: impl Into<Option<GoalId>>) {
    w.goals_mut().remove(goal);
}

/// Frees the goal object `goal` without its destroy.
#[cfg(test)]
pub fn dealloc(goal: impl Into<Option<GoalId>>, sim_world: &mut crate::World) {
    GoalUpdate::FreeSlot.apply(goal, sim_world);
}

#[cfg(test)]
pub(super) fn goal_counter() -> u32 {
    crate::world::game_hooks::with_world(World::goal_counter)
}

#[cfg(test)]
#[path = "goal_obj_tests.rs"]
mod tests;
