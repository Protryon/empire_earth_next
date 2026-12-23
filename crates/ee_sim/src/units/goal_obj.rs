//! Goal keys encode generational IDs in the world's goal arena. The arena owns both
//! the base fields and the kind-specific state. Release each arena borrow before
//! invoking a host callback, including destruction and cloning.
// `c_long` and `c_ulong` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{GoalId, PatrolGroupId, PlayerHandle, UnitHandle};
use crate::units::rust_goal::{GoalAction, GoalArgs};

use crate::units::gather::GOAL_GATHER;

use crate::units::location::GOAL_LOCATION;
use crate::units::rust_goal::{EeUnitsGoalContext, EeUnitsGoalHost, EeUnitsGoalIo, GoalEffect, GoalUpdate};
use crate::world::goal::Goals;
use crate::world::state::World;
use ee_base::fs::ResultCode as _;

/// Runs `f` with a mutable borrow of the simulation's [`Goals`] arena.
#[cfg(test)]
pub(super) fn with_goals_mut<R>(f: impl FnOnce(&mut Goals) -> R) -> R {
    crate::world::game_hooks::with_world_mut(|w| f(w.goals_mut()))
}

/// A goal object's `mKind` in `w` (0 for none/stale).
pub fn goal_kind_at_in(w: &World, goal: impl Into<Option<GoalId>>) -> u8 {
    w.goals().get(goal).map_or(0, |x| x.kind)
}

/// The diagnostic line reports the base kind byte and the low 32 bits
/// of the same order's checksum.
pub fn checksum_entry(world: &World, goal: impl Into<Option<GoalId>>) -> (u8, u32) {
    let record = GoalRecord::in_world(world, goal);
    (record.base.map_or(0, |g| g.kind), record.checksum() as u32)
}

/// A goal object's `mID` in `w` (0 for none/stale).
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
    action: Option<u32>,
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
    if value == 0 && g.kind == crate::combat::goal_dispatch::GOAL_ATTACK_UNIT {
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

/// A goal object's `mIsActive` flag in `w` (false for none/stale).
pub fn goal_is_active_in(w: &World, goal: impl Into<Option<GoalId>>) -> bool {
    w.goals().get(goal).is_some_and(|x| x.is_active)
}

/// A goal object's `mStartTime` in `w` (0 for none/stale).
pub fn goal_start_time_in(w: &World, goal: impl Into<Option<GoalId>>) -> u32 {
    w.goals().get(goal).map_or(0, |x| x.start_time)
}

/// A goal object's `mCreationTime` in `w` (0 for none/stale).
pub fn goal_creation_time_in(w: &World, goal: impl Into<Option<GoalId>>) -> u32 {
    w.goals().get(goal).map_or(0, |x| x.creation_time)
}

/// Sets a goal object's `mAction` in `w`.
pub fn goal_set_action_in(w: &mut World, goal: impl Into<Option<GoalId>>, value: u32) {
    if let Some(x) = w.goals_mut().get_mut(goal) {
        x.action = value;
    }
}

/// Sets a goal object's `mStartTime` in `w`.
pub fn goal_set_start_time_in(w: &mut World, goal: impl Into<Option<GoalId>>, value: u32) {
    if let Some(x) = w.goals_mut().get_mut(goal) {
        x.start_time = value;
    }
}

/// A unit action starts its current goal at the time read from the same World.
pub(super) fn start_current(world: &mut World, unit: UnitHandle) {
    let Some(goal) = world.units().get_by_handle(unit).and_then(|u| u.complex.mGoalState) else { return };
    let now = world.game_time_ms();
    goal_set_start_time_in(world, goal, now);
}

/// Sets a goal object's `mID` in `w`.
pub fn goal_set_id_in(w: &mut World, goal: impl Into<Option<GoalId>>, value: u32) {
    if let Some(x) = w.goals_mut().get_mut(goal) {
        x.id = value;
    }
}

/// Sets a goal object's `mID`.
#[cfg(test)]
pub fn goal_set_id(goal: impl Into<Option<GoalId>>, value: u32) {
    with_goals_mut(|g| {
        if let Some(x) = g.get_mut(goal) {
            x.id = value;
        }
    });
}

/// Snapshot of a goal's base fields (for queries and tests).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GoalBaseSnapshot {
    pub is_active: bool,
    pub kind: u8,
    /// `mAction` (the action the goal starts: `kActionIdle` when made)
    pub action: u32,
    pub start_time: u32,
    pub creation_time: u32,
    /// `mID`: the goal's number (`sGoalCounter`'s value when made)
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
        use super::rust_goal::{Held, GOAL_CAST_CALAMITY, GOAL_EXPLORE, GOAL_PATROL, GOAL_UNLOAD_TRANSPORT};
        use super::{build, calamity, explore, gather, load, location, patrol, unload};
        use crate::world::GoalKind;
        let id = |held: Held| match held {
            Held::Object(handle) => {
                crate::world::UnitView::from_world_handle(self.world, handle).expect("a unit handle").id()
            }
            _ => 0,
        };
        match (self.base.map_or(0, |g| g.kind), self.kind) {
            (GOAL_LOCATION, Some(GoalKind::Location(value))) => location::checksum_of(*value),
            (GOAL_LOCATION, _) => location::checksum_of(Default::default()),
            (build::GOAL_BUILD_REPAIR, _) => build::BuildIdentity::read(self).checksum(),
            (GOAL_PATROL, _) => patrol::checksum_in(self),
            (GOAL_GATHER, Some(GoalKind::Gather(value))) => gather::checksum_of(*value, id),
            (GOAL_GATHER, _) => gather::checksum_of(gather::Gather::empty(), id),
            (GOAL_CAST_CALAMITY, Some(GoalKind::Calamity(value))) => calamity::checksum_of(*value, id),
            (GOAL_CAST_CALAMITY, _) => calamity::checksum_of(calamity::EMPTY, id),
            (GOAL_EXPLORE, Some(GoalKind::Explore(value))) => value.checksum(),
            (GOAL_EXPLORE, _) => explore::Explore::default().checksum(),
            (GOAL_UNLOAD_TRANSPORT, Some(GoalKind::Unload(value))) => unload::checksum_of(*value, id),
            (GOAL_UNLOAD_TRANSPORT, _) => unload::checksum_of(unload::EMPTY, id),
            (load::GOAL_LOAD_TRANSPORT | load::GOAL_LOAD_GARRISON, Some(GoalKind::Load(value))) => {
                load::checksum_of(value, id)
            }
            (kind @ (load::GOAL_LOAD_TRANSPORT | load::GOAL_LOAD_GARRISON), _) => {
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

    pub(super) fn prepare(self, goal: Option<GoalId>, action: GoalAction) -> (u8, u32, GoalCall) {
        self.prepare_targeted(goal, action, None)
    }

    /// A trigger can supply its actor and event alongside the linked record.
    /// Other callers may only know the targets when invoking the prepared call.
    fn prepare_targeted(self, goal: Option<GoalId>, action: GoalAction, args: Option<GoalArgs>) -> (u8, u32, GoalCall) {
        use super::build::{BuildIdentity, GOAL_BUILD_REPAIR};
        use super::rust_goal::GOAL_PATROL;
        let (kind, id) = self.base.map_or((0, 0), |g| (g.kind, g.id));
        #[cfg(test)]
        if !self.world.goals().executes_orders() {
            return (kind, id, GoalCall { goal, action, dispatch: self.order().dispatch(action) });
        }
        if let Some(answer) = crate::combat::goal_dispatch::prepare_read(self, action, args) {
            return (kind, id, GoalCall { goal, action, dispatch: Dispatch::Combat(answer) });
        }
        let dispatch = match (kind, action, args) {
            (super::rust_goal::GOAL_CAST_CALAMITY, GoalAction::Evaluate, Some(GoalArgs::Event(Some(unit), event))) => {
                Dispatch::CastCondition(super::calamity::CastCondition::read(self, unit, event.into()))
            }
            #[cfg(not(test))]
            (GOAL_BUILD_REPAIR, GoalAction::Evaluate, Some(GoalArgs::Event(Some(worker), event)))
                if event == super::build::TRIGGER_BUILDING_REPAIRED =>
            {
                Dispatch::Completion(super::build::BuildingCheck::read(self, worker))
            }
            (GOAL_BUILD_REPAIR, GoalAction::Checksum, _) => Dispatch::Checksum(BuildIdentity::read(self).checksum()),
            (GOAL_BUILD_REPAIR, GoalAction::Dump, _) => Dispatch::BuildDump(BuildIdentity::read(self)),
            (GOAL_PATROL, GoalAction::Checksum, _) => Dispatch::Checksum(super::patrol::checksum_in(self)),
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
        self.base.filter(|b| b.kind == GOAL_LOCATION).map(|_| self.body.location().auto_waypoint)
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

/// `kActionIdle`
#[cfg(test)]
const ACTION_IDLE: u32 = 5000;

/// Allocates a new goal in `w` stamped with `time`.
pub fn goal_new_in(w: &mut World, kind: u8, arg: bool, time: u32) -> GoalId {
    w.goals_mut().alloc(kind, arg, time)
}

/// `EEUnitGoal(inKind, inArg)` (0x23c375): an active, idle goal of `kind` with the next id, stamped with the game
/// time, its kind's state not made yet (the kinds' `NEW_*` operations make it). Its generational handle.
#[cfg(test)]
pub fn goal_new(kind: u8, arg: bool, sim_world: &mut crate::World) -> GoalId {
    goal_new_for(crate::units::rust_goal::TEST_GOAL_OWNER, kind, arg, sim_world)
}

pub fn goal_new_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    kind: u8,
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
    Bare(u8),
    Ground([f32; 3]),
    Location(crate::units::location::EeUnitsLocationGoal),
    Explore,
    ScoutFish,
    Patrol,
    PatrolRoute { group: Option<PatrolGroupId>, target: Option<UnitHandle> },
    TownPatrol(PatrolGroupId),
    CopyPatrol(super::patrol::Patrol),
    Saved(u8),
}

impl GoalSeed {
    pub(crate) fn insert_in(self, world: &mut World, arg: bool) -> Option<GoalId> {
        use crate::units::rust_goal::{GOAL_EXPLORE, GOAL_PATROL};
        use crate::world::GoalKind;
        let loading = matches!(self, Self::Saved(_));
        let (kind, state) = match self {
            Self::Bare(kind) => (kind, GoalKind::Empty),
            Self::Attack { attacker, target, convert } => {
                let goal = Self::Bare(crate::combat::goal_dispatch::GOAL_ATTACK_UNIT).insert_in(world, arg)?;
                #[cfg(test)]
                if !world.goals().executes_orders() {
                    return Some(goal);
                }
                crate::combat::goal_attack::create_in(world, goal, attacker, target, convert);
                return Some(goal);
            }
            Self::BuildByWorker { worker, target } => {
                let player = super::rec::unit_in(world, worker).and_then(|u| world.player_key(u.rts.mPlayer?));
                return Self::Build { player, target: Some(target) }.insert_in(world, arg);
            }
            Self::Build { player, target } => {
                let goal = Self::Bare(super::build::GOAL_BUILD_REPAIR).insert_in(world, arg)?;
                #[cfg(test)]
                if !world.goals().executes_orders() {
                    return Some(goal);
                }
                GoalLinks::Build(super::build::BuildSite { player, target }).install(world, goal);
                return Some(goal);
            }
            Self::Cast(order) => {
                let goal = Self::Bare(super::rust_goal::GOAL_CAST_CALAMITY).insert_in(world, arg)?;
                #[cfg(test)]
                if !world.goals().executes_orders() {
                    return Some(goal);
                }
                GoalLinks::Cast(order).install(world, goal);
                return Some(goal);
            }
            Self::Heal(patient) => {
                let goal = Self::Bare(crate::combat::goal_heal::GOAL_HEAL_UNIT).insert_in(world, arg)?;
                #[cfg(test)]
                if !world.goals().executes_orders() {
                    return Some(goal);
                }
                crate::combat::goal_heal::create_in(world, goal, patient);
                return Some(goal);
            }
            Self::TownPatrol(group) => {
                let last = world.patrol_groups().get(group).and_then(|r| r.points().last().copied());
                let target = last.and_then(UnitHandle::from_u64);
                return Self::PatrolRoute { group: Some(group), target }.insert_in(world, arg);
            }
            Self::CopyPatrol(patrol) => {
                let group = patrol.group_handle();
                let target = group.and_then(|group| world.patrol_groups().get(group)).and_then(|route| {
                    let point = UnitHandle::opt_u64(patrol.target_handle());
                    UnitHandle::from_u64(route.adjacent_to(world.units(), point, false))
                });
                return Self::PatrolRoute { group, target }.insert_in(world, arg);
            }
            Self::PatrolRoute { group, target } => {
                let goal = Self::Bare(GOAL_PATROL).insert_in(world, arg)?;
                #[cfg(test)]
                if !world.goals().executes_orders() {
                    return Some(goal);
                }
                super::patrol::install_in(world, goal, group, target);
                return Some(goal);
            }
            Self::Gather { resource, storage } => {
                let goal = Self::Bare(super::gather::GOAL_GATHER).insert_in(world, arg)?;
                #[cfg(test)]
                if !world.goals().executes_orders() {
                    return Some(goal);
                }
                super::gather::NewGather { goal, resource, storage }.prepare_in(world);
                return Some(goal);
            }
            Self::Ground(point) => (
                crate::combat::goal_dispatch::GOAL_ATTACK_GROUND,
                GoalKind::AttackGround(crate::combat::goal_objects::GroundGoal { target: point.map(f32::to_bits) }),
            ),
            Self::Location(record) => (GOAL_LOCATION, GoalKind::Location(record)),
            Self::Explore => (GOAL_EXPLORE, GoalKind::Explore(Default::default())),
            Self::ScoutFish => (GOAL_EXPLORE, GoalKind::Explore(super::explore::Explore::for_fish())),
            #[cfg(test)]
            Self::Patrol | Self::Saved(GOAL_PATROL) if !world.goals().executes_orders() => {
                (GOAL_PATROL, GoalKind::Empty)
            }
            Self::Patrol => (GOAL_PATROL, crate::units::goal_calls::empty_goal(world, GOAL_PATROL)?),
            Self::Saved(kind) => (kind, crate::units::goal_calls::empty_goal(world, kind)?),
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
    SavedLoad(u8),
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
        use super::{
            build::GOAL_BUILD_REPAIR,
            load::{GOAL_LOAD_GARRISON, GOAL_LOAD_TRANSPORT},
            rust_goal::{GOAL_CAST_CALAMITY, GOAL_PATROL, GOAL_UNLOAD_TRANSPORT},
        };
        #[cfg(test)]
        if !world.goals().executes_orders() {
            return None;
        }
        let goal = goal.into()?;
        let links = match world.goals().get(goal)?.kind {
            GOAL_BUILD_REPAIR => Self::SavedBuild { major: version.major, minor: version.minor },
            GOAL_CAST_CALAMITY => Self::SavedCast,
            crate::combat::goal_heal::GOAL_HEAL_UNIT => Self::SavedHeal,
            GOAL_PATROL => Self::SavedPatrol,
            GOAL_UNLOAD_TRANSPORT => Self::SavedUnload { snapshot: None, version },
            kind @ (GOAL_LOAD_TRANSPORT | GOAL_LOAD_GARRISON) => Self::SavedLoad(kind),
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
    let handle = UnitHandle::from_raw(lookup.resolve_in(world, id));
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

/// The typed calls of a file the goals make ([`ee_base::fs::FileHandle`]; a test file in the tests).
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

impl GoalFile for ee_base::fs::FileHandle {
    fn is_open(&mut self) -> bool {
        ee_base::fs::FsFile::is_open(self)
    }
    fn write_u32(&mut self, v: u32) -> i32 {
        ee_base::fs::FsWrite::write_u32(self, v).code()
    }
    fn write_i32(&mut self, v: i32) -> i32 {
        ee_base::fs::FsWrite::write_i32(self, v).code()
    }
    fn write_f32(&mut self, v: f32) -> i32 {
        ee_base::fs::FsWrite::write_f32(self, v).code()
    }
    fn write_bool(&mut self, v: bool) -> i32 {
        ee_base::fs::FsWrite::write_bool(self, v).code()
    }
    fn read_u32(&mut self, v: &mut u32) -> i32 {
        ee_base::fs::FsFile::read_u32(self).store_in(v)
    }
    fn read_i32(&mut self, v: &mut i32) -> i32 {
        ee_base::fs::FsFile::read_i32(self).store_in(v)
    }
    fn read_f32(&mut self, v: &mut f32) -> i32 {
        ee_base::fs::FsFile::read_f32(self).store_in(v)
    }
    fn read_bool(&mut self, v: &mut bool) -> i32 {
        ee_base::fs::FsFile::read_bool(self).store_in(v)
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
        let goal = GoalSeed::Bare(super::rust_goal::GOAL_UNLOAD_TRANSPORT)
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
    kind: u8,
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
    crate::units::rust_goal::run_goal_in(owner, (action, kind), Some(goal), args, io, &host, sim_world);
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
    Kind(u8),
    Build(crate::units::build::BuildRead, crate::units::build::Build),
    Patrol(crate::units::patrol::PatrolRead, crate::units::patrol::Patrol),
    Calamity(crate::units::calamity::CastRead, crate::units::calamity::Cast),
    Archive(u8, crate::units::rust_goal::GoalBase),
    Gather(crate::units::gather::GatherRead, crate::units::gather::Gather),
    Location(crate::units::location::LocationRead, crate::units::location::EeUnitsLocationGoal),
}

fn resolve_dispatch(record: Option<&crate::world::Goal>, action: GoalAction) -> Dispatch {
    record.map(GoalOrder::from_record).unwrap_or_default().dispatch(action)
}

impl GoalOrder {
    fn dispatch(self, action: GoalAction) -> Dispatch {
        use crate::units::rust_goal::BodySnapshot;
        let Some(record) = self.base else { return Dispatch::Kind(0) };
        if matches!(action, GoalAction::Save | GoalAction::Load) {
            return Dispatch::Archive(record.kind, record.into());
        }
        match (record.kind, self.body) {
            (crate::units::build::GOAL_BUILD_REPAIR, BodySnapshot::Build(b)) => {
                if let Some(read) = crate::units::build::BuildRead::for_action(action) {
                    return Dispatch::Build(read, b);
                }
            }
            (crate::units::rust_goal::GOAL_PATROL, BodySnapshot::Patrol(p)) => {
                if let Some(read) = crate::units::patrol::PatrolRead::for_action(action) {
                    return Dispatch::Patrol(read, p);
                }
            }
            (crate::units::rust_goal::GOAL_CAST_CALAMITY, BodySnapshot::Calamity(c)) => {
                if let Some(read) = crate::units::calamity::CastRead::for_action(action) {
                    return Dispatch::Calamity(read, c);
                }
            }
            (GOAL_GATHER, BodySnapshot::Gather(g)) => {
                if let Some(read) = crate::units::gather::GatherRead::for_action(action) {
                    return Dispatch::Gather(read, g);
                }
            }
            (GOAL_LOCATION, BodySnapshot::Location(l)) => {
                if let Some(read) = crate::units::location::LocationRead::for_action(action) {
                    return Dispatch::Location(read, l);
                }
            }
            (crate::units::rust_goal::GOAL_UNLOAD_TRANSPORT, BodySnapshot::Unload(u))
                if matches!(
                    action,
                    GoalAction::Clone
                        | GoalAction::Checksum
                        | GoalAction::Dump
                        | GoalAction::DebugLine
                        | GoalAction::DebugText
                        | GoalAction::Location
                        | GoalAction::Destination
                        | GoalAction::Start
                        | GoalAction::Repair
                        | GoalAction::Evaluate
                        | GoalAction::ReplaceUnit
                        | GoalAction::Suits
                        | GoalAction::UnloadSetTransport
                        | GoalAction::UnloadCanUnload
                        | GoalAction::UnloadForgetTransport
                        | GoalAction::UnloadSetDestination
                        | GoalAction::UnloadFields
                ) =>
            {
                return Dispatch::Unload(u);
            }
            (
                crate::units::load::GOAL_LOAD_TRANSPORT | crate::units::load::GOAL_LOAD_GARRISON,
                BodySnapshot::Load(l),
            ) => {
                if let Some(read) = crate::units::load::ManifestRead::for_action(action) {
                    return Dispatch::Manifest(read, l);
                }
            }
            (crate::units::rust_goal::GOAL_EXPLORE, BodySnapshot::Explore(search)) => {
                if let Some(read) = search.prepare(action) {
                    return Dispatch::Explore(read);
                }
            }
            _ => {}
        }
        Dispatch::Kind(record.kind)
    }
}

/// A goal's answer to a trigger when its record and the units it names hold it: no search, no recorded query and no
/// change to the world. `None` leaves the trigger to [`GoalAction::Evaluate`], which gives the same answers.
fn known_answer(world: &World, goal: &crate::world::Goal, unit: &crate::world::Unit, event: u32) -> Option<bool> {
    use super::rust_goal::{base_condition, GOAL_PATROL};
    use crate::world::GoalKind;
    #[cfg(test)]
    if !world.goals().executes_orders() {
        return None;
    }
    let trigger = i64::from(event);
    match (goal.kind, &goal.state) {
        (GOAL_GATHER, GoalKind::Gather(gather)) => gather.known_answer(world, unit, trigger),
        (GOAL_LOCATION, GoalKind::Location(location)) => location.known_answer(trigger),
        (GOAL_PATROL, _) => Some(base_condition(trigger)),
        (super::build::GOAL_BUILD_REPAIR, _) if !super::build::is_site_trigger(trigger) => {
            Some(base_condition(trigger))
        }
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
        self.record.is_some_and(|record| record.kind == kind as u8)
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
            (GOAL_LOCATION, crate::world::GoalKind::Location(location)) => Some(location.location),
            _ => None,
        }
    }

    pub(super) fn movement(&self) -> Option<crate::units::location::EeUnitsLocationGoal> {
        self.record.and_then(crate::units::location::movement_of)
    }

    /// The goal's answer to a trigger of `unit`, or the call that finds it.
    pub(super) fn evaluate(&self, unit: &crate::world::Unit, event: u32) -> super::cls_condition::GoalTrigger {
        use super::cls_condition::GoalTrigger;
        if let Some(answer) = self.record.and_then(|goal| known_answer(self.world, goal, unit, event)) {
            return GoalTrigger::Answered(answer);
        }
        let args = GoalArgs::Event(unit.key(), i64::from(event));
        let record = GoalRecord::from_base(self.world, self.id, self.record);
        GoalTrigger::Call(record.prepare_targeted(self.id, GoalAction::Evaluate, Some(args)).2)
    }

    pub(super) fn prepare(&self, action: GoalAction) -> GoalCall {
        GoalRecord::from_base(self.world, self.id, self.record).prepare(self.id, action).2
    }
}

impl crate::units::step::UnitStep<'_> {
    pub(super) fn current_goal_call(self, action: GoalAction) -> GoalCall {
        let goal = self.key.and_then(|id| self.world.units().get(id)).and_then(|unit| unit.complex.mGoalState);
        GoalLink::read(self.world, goal).prepare(action)
    }
}

/// A single operation resolved alongside its owner's goal link. Consume it
/// immediately after releasing the world, before any intervening host call.
pub(super) struct GoalCall {
    goal: Option<GoalId>,
    action: GoalAction,
    dispatch: Dispatch,
}

impl GoalCall {
    /// Resolve the queue entry and the pointed-to record in one generation.
    /// No reads or callbacks intervene before the resulting call runs.
    #[cfg(test)]
    pub(super) fn queued(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: UnitHandle,
        (queue, index): (usize, usize),
        action: GoalAction,
        sim_world: &crate::World,
    ) -> Self {
        super::unit_queries::UnitQueries { unit, class: None }.inspect_link_for(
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
    pub(super) fn queue_entry(
        owner: &dyn crate::world::game_hooks::GameWorld,
        goal: impl Into<Option<GoalId>>,
        action: GoalAction,
        sim_world: &crate::World,
    ) -> (u8, Self) {
        debug_assert!(matches!(action, GoalAction::Save | GoalAction::Load));
        let (kind, _, call) = prepare_call(owner, goal, action, None, sim_world);
        (kind, call)
    }

    pub(super) fn archive_in(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        file: ee_base::fs::FileHandle,
        (major, minor): (u32, u32),
        sim_world: &mut crate::World,
    ) -> i32 {
        let context = EeUnitsGoalContext { file, ..Default::default() };
        self.run_in(
            owner,
            GoalArgs::Version(major, minor),
            &mut EeUnitsGoalIo::default(),
            &EeUnitsGoalHost { context },
            sim_world,
        ) as i32
    }

    /// SetOwner on an attack changes only its attacker. Other handlers
    /// (notably a calamity) can release references and must run after the borrow.
    pub(super) fn bind_owner(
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
        if let Some(attack) = record.filter(|g| g.kind == crate::combat::goal_dispatch::GOAL_ATTACK_UNIT) {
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
                GOAL_LOCATION
                    | GOAL_GATHER
                    | crate::units::build::GOAL_BUILD_REPAIR
                    | crate::units::load::GOAL_LOAD_GARRISON
                    | crate::units::load::GOAL_LOAD_TRANSPORT
                    | crate::units::rust_goal::GOAL_EXPLORE
                    | crate::units::rust_goal::GOAL_PATROL
                    | crate::units::rust_goal::GOAL_UNLOAD_TRANSPORT
                    | crate::units::rust_goal::GOAL_HEAL_UNIT
                    | crate::combat::goal_dispatch::GOAL_ATTACK_GROUND
            )
        }) {
            return None;
        }
        Some(Self::from_record(goal, GoalAction::SetOwner, record))
    }

    pub(super) fn from_record(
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
    pub(super) fn replace_for(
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

    fn run_in(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        args: GoalArgs,
        io: &mut EeUnitsGoalIo,
        host: &EeUnitsGoalHost,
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
                run_record_in(scoped, (self.action, kind), self.goal, args, io, base, sim_world)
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
) -> (u8, u32, GoalCall) {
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
) -> (u8, u32, [f32; 3]) {
    let (kind, id, call) = prepare_call(owner, goal, GoalAction::Location, None, sim_world);
    (kind, id, call.location_for_owner(owner, sim_world))
}

#[cfg(not(test))]
impl GoalCall {
    pub(super) fn location_for_owner(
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
    pub(super) fn point_for_owner(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        seed: [f32; 3],
        sim_world: &mut crate::World,
    ) -> [f32; 3] {
        debug_assert!(matches!(self.action, GoalAction::Location | GoalAction::CalamityTargetLocation));
        self.point(owner, None, seed, sim_world)
    }

    pub(super) fn destination_for(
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
    use crate::units::{
        build::GOAL_BUILD_REPAIR,
        load::{GOAL_LOAD_GARRISON, GOAL_LOAD_TRANSPORT},
        rust_goal::{GOAL_CAST_CALAMITY, GOAL_EXPLORE, GOAL_PATROL, GOAL_UNLOAD_TRANSPORT},
    };
    use crate::world::GoalKind;
    let Some(record) = goals.get_mut(goal) else {
        return GoalEffect::Done;
    };
    match (record.kind, &record.state) {
        (GOAL_LOCATION | GOAL_EXPLORE, _)
        | (
            GOAL_BUILD_REPAIR
            | GOAL_LOAD_GARRISON
            | GOAL_LOAD_TRANSPORT
            | GOAL_UNLOAD_TRANSPORT
            | GOAL_CAST_CALAMITY
            | GOAL_GATHER
            | GOAL_PATROL,
            GoalKind::Empty,
        ) => {
            goals.remove(goal);
            GoalEffect::Done
        }
        (GOAL_BUILD_REPAIR, GoalKind::Build(_))
        | (GOAL_LOAD_GARRISON | GOAL_LOAD_TRANSPORT, GoalKind::Load(_))
        | (GOAL_UNLOAD_TRANSPORT, GoalKind::Unload(_))
        | (GOAL_CAST_CALAMITY, GoalKind::Calamity(_))
        | (GOAL_GATHER, GoalKind::Gather(_))
        | (GOAL_PATROL, GoalKind::Patrol(_)) => GoalEffect::Detached(std::mem::take(&mut record.state)),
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
                    (GoalAction::Destroy, kind),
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
        (GOAL_LOCATION, GoalKind::Location(l)) => Some(GoalSeed::Location(*l)),
        (crate::units::rust_goal::GOAL_EXPLORE, GoalKind::Explore(search)) if search.fishing => {
            Some(GoalSeed::ScoutFish)
        }
        (crate::units::rust_goal::GOAL_EXPLORE, _) => Some(GoalSeed::Explore),
        (crate::units::rust_goal::GOAL_PATROL, GoalKind::Patrol(p)) => Some(GoalSeed::CopyPatrol(*p)),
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
            record.filter(|r| r.kind == super::rust_goal::GOAL_UNLOAD_TRANSPORT).map(|r| &r.state)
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
pub(super) fn ee_units_goal_counter() -> u32 {
    crate::world::game_hooks::with_world(World::goal_counter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_heal_repair_retains_the_complex_unit_and_preserves_the_saved_timer() {
        use crate::combat::goal_heal::{EeCombatHealGoal, GOAL_HEAL_UNIT};
        let mut world = World::new();
        world.goals_mut().enable_fixture_orders();
        let (parent, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let (part, child) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
        world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(parent);
        world.unit_ids.register(41, child as usize);
        let goal = world.goals_mut().alloc(GOAL_HEAL_UNIT, false, 0);
        let version = crate::units::dop_repair::Version { major: 1, minor: 0 };
        for (target, status) in [(43, 3), (41, 0)] {
            let saved = EeCombatHealGoal {
                target: None,
                saved: std::num::NonZeroU32::new(target),
                elapsed: 81,
                location: [1, 2, 3],
            };
            world.goals_mut().set_kind_state(goal, crate::world::GoalKind::Heal(saved));
            assert_eq!(GoalLinks::repair_queued(&mut world, goal, version), Some(status));
            let expected = if status == 0 { handle } else { 0 };
            assert_eq!(
                GoalRecord::in_world(&world, goal).heal(),
                EeCombatHealGoal { target: UnitHandle::from_u64(expected), saved: None, ..saved }
            );
        }
        assert_eq!(world.units().holders(parent), Some(2));
        assert_eq!(world.units().holders(part), Some(1));
    }

    #[test]
    fn goal_allocation_distinguishes_saved_and_live_targets() {
        use crate::units::unit_queries::{SavedComplex, UnitQueries};
        let mut world = World::new();
        world.goals_mut().enable_fixture_orders();
        let mut add = || {
            let mut carrier = Box::new(crate::world::Unit::new(true));
            carrier.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            let (key, handle) = world.units_mut().insert(carrier, true);
            world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
            (key, handle)
        };
        let (loaded, saved) = add();
        let (registered, live) = add();
        let id = 0x0100_0007;
        world.units_mut().get_mut(loaded).unwrap().rts.mUnitID = id;
        let mut player = Box::new(crate::world::Player::new());
        player.buckets[7].first = saved as usize;
        player.buckets[7].count = 1;
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
        world.unit_ids.register(id, live as usize);
        let holders = world.units().holders(loaded).unwrap();
        let live_holders = world.units().holders(registered).unwrap();
        let (first, pending) =
            UnloadOrder { transport: SavedComplex(id), arg: true, tile: [-3, 4] }.prepare_in(&mut world);
        assert!(pending.is_none());
        let (second, pending) =
            UnloadOrder { transport: UnitQueries::order(id).unit, arg: false, tile: [2, 1] }.prepare_in(&mut world);
        assert!(pending.is_none());
        let Some(PreparedClone::Copied(copy)) =
            (CloneOrder { goal: Some(first), dispatch_missing: false }).prepare_in(&mut world)
        else {
            panic!("empty carrier clone should be installed")
        };
        for (goal, transport, tile, arg) in
            [(first, saved, (-3, 4), true), (second, live, (2, 1), false), (copy, saved, (-3, 4), true)]
        {
            let record = world.goals().get(goal).unwrap();
            let crate::world::GoalKind::Unload(u) = &record.state else { panic!("expected unload state") };
            assert_eq!((u.transport(), u.destination(), record.b1c), (UnitHandle::from_u64(transport), tile, arg));
        }
        assert_eq!(world.units().holders(loaded), Some(holders + 2));
        assert_eq!(world.units().holders(registered), Some(live_holders + 1));
    }

    #[test]
    fn prepared_locations_follow_the_arena_even_for_equal_goal_ids() {
        let prepare = |x| {
            let mut world = World::new();
            world.goals_mut().enable_fixture_orders();
            let state = crate::units::location::EeUnitsLocationGoal { location: [x, 1., 2.], ..Default::default() };
            let id = GoalSeed::Location(state).insert_in(&mut world, false).unwrap();
            GoalLink::read(&world, Some(id)).prepare(GoalAction::Location)
        };
        let a = prepare(3042.);
        let b = prepare(81.);
        assert_eq!(a.goal, b.goal);
        let stale = GoalLink::read(&World::new(), a.goal).prepare(GoalAction::Location);
        assert!(matches!(a.dispatch, Dispatch::Location(_, l) if l.location == [3042.,1.,2.]));
        assert!(matches!(b.dispatch, Dispatch::Location(_, l) if l.location == [81.,1.,2.]));
        assert!(matches!(stale.dispatch, Dispatch::Kind(0)));
    }

    #[test]
    fn combat_reads_keep_the_patient_and_attempts_from_the_prepared_generation() {
        use crate::combat::{
            goal_dispatch::GOAL_ATTACK_UNIT,
            goal_heal::{EeCombatHealGoal, GOAL_HEAL_UNIT},
        };
        use crate::world::{
            game_hooks::{GameWorld, TestOwner},
            GoalKind,
        };
        let session = TestOwner::default();
        let owner: &dyn GameWorld = &session;
        let (point, sum, attempts, unchanged) = owner.update(|world| {
            world.goals_mut().enable_fixture_orders();
            let mut patient = Box::new(crate::world::Unit::new(true));
            patient.rts.mUnitID = 41;
            patient.physical_model.location.m[0][3] = -0.;
            patient.physical_model.location.m[1][3] = 8.5;
            let (id, target) = world.units_mut().insert(patient, false);
            let heal = world.goals_mut().alloc(GOAL_HEAL_UNIT, false, 0);
            let attack = world.goals_mut().alloc(GOAL_ATTACK_UNIT, false, 0);
            world.goals_mut().get_mut(attack).unwrap().path_attempts = i32::MAX;
            world.goals_mut().set_kind_state(
                heal,
                GoalKind::Heal(EeCombatHealGoal {
                    target: UnitHandle::from_u64(target),
                    elapsed: 11,
                    ..Default::default()
                }),
            );
            let link = GoalLink::read(world, Some(heal));
            let point = link.prepare(GoalAction::Location);
            let sum = link.prepare(GoalAction::Checksum);
            let attempts = GoalLink::read(world, Some(attack)).prepare(GoalAction::MaxPathAttempts);
            world.units_mut().remove(id);
            world.goals_mut().set_kind_state(heal, GoalKind::Heal(Default::default()));
            world.goals_mut().get_mut(attack).unwrap().path_attempts = 0;
            (point, sum, attempts, GoalLink::read(world, Some(heal)).prepare(GoalAction::Location))
        });
        let p = owner.update(|sim_world| point.point_for_owner(owner, [1., 2., 3.], sim_world));
        assert_eq!(p.map(f32::to_bits), [-0.0_f32, 8.5, 0.].map(f32::to_bits));
        assert_eq!(owner.update(|sim_world| sum.invoke_in(owner, GoalArgs::None, sim_world)), 52);
        assert_eq!(
            owner.update(|sim_world| attempts.invoke_in(owner, GoalArgs::None, sim_world)),
            i64::from(i32::MAX) + 1
        );
        assert_eq!(owner.update(|sim_world| unchanged.point_for_owner(owner, [1., 2., 3.], sim_world)), [1., 2., 3.]);
    }

    #[test]
    fn prepared_ground_text_keeps_its_point_but_archive_waits_for_the_base_stream() {
        use crate::combat::goal_objects::GroundGoal;
        use crate::world::GoalKind;
        let mut world = World::new();
        world.goals_mut().enable_fixture_orders();
        let goal = GoalSeed::Ground([1.5, -2.25, 0.]).insert_in(&mut world, false).unwrap();
        let record = GoalRecord::in_world(&world, goal);
        for op in [GoalAction::Save, GoalAction::Load] {
            assert!(matches!(record.prepare(Some(goal), op).2.dispatch, Dispatch::Archive(..)));
        }
        let call = record.prepare(Some(goal), GoalAction::DebugLine).2;
        world.goals_mut().set_kind_state(goal, GoalKind::AttackGround(GroundGoal { target: [0; 3] }));
        let session = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let host = EeUnitsGoalHost::default();
        (&session as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| call.run_in(&session, GoalArgs::None, &mut EeUnitsGoalIo::default(), &host, sim_world));
        assert_eq!(host.context.dump.into_inner(), " attack grnd 1.50,-2.25:");
        assert_eq!(
            (&session as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| debug_line(&session, goal, sim_world)),
            " attack grnd 0.00,0.00:"
        );
    }

    #[test]
    fn debug_line_uses_the_supplied_arena_and_a_fresh_buffer() {
        let mut world = World::new();
        world.goals_mut().enable_fixture_orders();
        let state = crate::units::location::EeUnitsLocationGoal {
            location: [1.5, -2., 3.],
            auto_waypoint: true,
            ..Default::default()
        };
        let goal = GoalSeed::Location(state).insert_in(&mut world, false).unwrap();
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let expected = "loc 1.50,-2.00,3.00: auto(1)";
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| debug_line(&owner, goal, sim_world)),
            expected
        );
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld)
                .update(|sim_world| debug_line(&owner, goal, sim_world)),
            expected
        );
    }

    #[test]
    fn goal_in_world_helpers_work_without_global_world() {
        let mut world = World::new();
        let g = goal_new_in(&mut world, 9, true, 1234);
        assert_eq!(goal_kind_at_in(&world, g), 9);
        assert!(goal_b1c_in(&world, g));
        assert!(!goal_b1d_in(&world, g));
        assert!(goal_is_active_in(&world, g));
        assert_eq!(goal_creation_time_in(&world, g), 1234);
        goal_set_b1d_in(&mut world, g, true);
        goal_set_path_attempts_in(&mut world, g, 2);
        goal_add_path_attempts_in(&mut world, g, 3);
        goal_set_action_in(&mut world, g, 42);
        goal_set_start_time_in(&mut world, g, 5678);
        goal_set_id_in(&mut world, g, 99);
        assert!(goal_b1d_in(&world, g));
        assert_eq!(goal_path_attempts_in(&world, g), 5);
        assert_eq!(goal_start_time_in(&world, g), 5678);
        assert_eq!(goal_id_at_in(&world, g), 99);
        let snap = goal_base_in(&world, g).unwrap();
        assert_eq!((snap.action, snap.id, snap.path_attempts, snap.b1d), (42, 99, 5, true));
        dealloc_in(&mut world, g);
        assert!(goal_base_in(&world, g).is_none());
    }

    #[test]
    fn a_prepared_action_keeps_its_generation_and_never_dispatches_to_a_replacement() {
        use crate::units::step::UnitStep;
        let mut world = World::new();
        let id = world.goals_mut().alloc(GOAL_LOCATION, true, 0);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.complex.mGoalState = Some(id);
        let (key, handle) = world.units_mut().insert(unit, false);
        let call = UnitStep::new(&mut world, handle, false).current_goal_call(GoalAction::Work);
        world.goals_mut().remove(id);
        let other = world.goals_mut().alloc(GOAL_GATHER, true, 0);
        assert_ne!(other, id);
        assert_eq!(call.goal, Some(id));
        let stale = UnitStep::new(&mut world, handle, false).current_goal_call(GoalAction::Step);
        assert_eq!(stale.goal, Some(id));
        assert!(matches!(stale.dispatch, Dispatch::Kind(0)));
        world.units_mut().remove(key);
        let missing = UnitStep::new(&mut world, handle, false).current_goal_call(GoalAction::FaceYaw);
        assert_eq!(missing.goal, None);
        assert!(matches!(missing.dispatch, Dispatch::Kind(0)));
    }

    #[test]
    fn current_goal_is_stamped_by_live_generation_only() {
        let mut world = World::new();
        let goal = world.goals_mut().alloc(GOAL_LOCATION, false, 123);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.complex.mGoalState = Some(goal);
        let (_, handle) = world.units_mut().insert(unit, false);
        world.goals_mut().get_mut(goal).unwrap().start_time = 42;
        start_current(&mut world, UnitHandle::from_u64(handle).unwrap());
        assert_eq!(goal_start_time_in(&world, goal), 0);
        world.goals_mut().remove(goal);
        let other = world.goals_mut().alloc(GOAL_LOCATION, false, 321);
        world.goals_mut().get_mut(other).unwrap().start_time = 17;
        start_current(&mut world, UnitHandle::from_u64(handle).unwrap());
        assert_eq!(goal_start_time_in(&world, other), 17);
    }

    #[test]
    fn attack_restart_only_resets_sidestep_at_zero_when_requested() {
        use crate::world::GoalKind;
        let mut goals = Goals::new();
        let goal = goals.alloc(crate::combat::goal_dispatch::GOAL_ATTACK_UNIT, false, 22);
        goals.set_kind_state(
            goal,
            GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
                sidestep: 5,
                target: UnitHandle::from_raw(44),
                ..Default::default()
            }),
        );
        for (attempts, reset, expected) in [(2, true, 5), (0, false, 5), (0, true, 0)] {
            update_attempts(&mut goals, goal, attempts, Some(8), reset);
            let g = goals.get(goal).unwrap();
            let GoalKind::AttackUnit(a) = &g.state else { panic!() };
            assert_eq!(
                (g.action, g.path_attempts, a.sidestep, a.target),
                (8, attempts, expected, UnitHandle::from_raw(44))
            );
        }
    }

    #[test]
    fn standalone_destroy_detaches_unload_and_keeps_its_base_until_free() {
        use crate::world::GoalKind;
        let mut goals = Goals::new();
        let id = goals.alloc(crate::units::rust_goal::GOAL_UNLOAD_TRANSPORT, false, 22);
        goals.set_kind_state(id, GoalKind::Unload(crate::units::unload::EMPTY));
        assert!(matches!(GoalUpdate::Detach.apply_in(&mut goals, id), GoalEffect::Detached(GoalKind::Unload(_))));
        let record = goals.get(id).unwrap();
        assert!(matches!(&record.state, GoalKind::Empty));
        assert_eq!(record.creation_time, 22);
        goals.set_kind_state(id, GoalKind::Unload(crate::units::unload::EMPTY));
        assert!(matches!(GoalUpdate::Delete.apply_in(&mut goals, id), GoalEffect::Detached(GoalKind::Unload(_))));
        GoalUpdate::FreeSlot.apply_in(&mut goals, id);
        assert!(goals.get(id).is_none());
    }

    #[test]
    fn cloning_missing_orders_keeps_unit_dispatch_distinct_and_never_allocates() {
        let mut world = World::new();
        let missing = |dispatch_missing| CloneOrder { goal: None, dispatch_missing };
        assert!(missing(true).prepare_in(&mut world).is_none());
        world.goals_mut().enable_fixture_orders();
        let before = world.goal_counter();
        assert!(missing(false).prepare_in(&mut world).is_none());
        let pending = missing(true).prepare_in(&mut world);
        assert!(matches!(pending, Some(PreparedClone::Dispatch(_, false))));
        assert_eq!(world.goal_counter(), before);
    }

    #[test]
    fn formation_clone_samples_the_selected_queue_before_copying() {
        let mut world = World::new();
        world.goals_mut().enable_fixture_orders();
        let goal = GoalSeed::Location(Default::default()).insert_in(&mut world, true).unwrap();
        let mut shipyard = Box::new(crate::world::Unit::new(true));
        world.units_mut().name(&mut shipyard);
        crate::units::goals::grow_unit_goal_queues(&mut shipyard, 3);
        shipyard.owned_goal_queue_mut(2).unwrap().goals.push(Some(goal));
        let (_, unit) = world.units_mut().insert(shipyard, false);
        for (index, expected) in [(0, false), (2, true)] {
            let order = CloneOrder { goal: Some(goal), dispatch_missing: false };
            let (clone, append) = (order, Some((UnitHandle::from_u64(unit).unwrap(), index))).prepare_in(&mut world);
            assert_eq!(append, expected);
            assert!(matches!(clone,Some(PreparedClone::Copied(copy)) if copy!=goal));
        }
    }

    #[test]
    fn location_clone_preserves_flags_but_gets_a_new_base() {
        use crate::world::GoalKind;
        let mut world = World::new();
        let state = crate::units::location::EeUnitsLocationGoal {
            group_movement: true,
            group_path_state: 9,
            auto_waypoint: true,
            ..Default::default()
        };
        world.goals_mut().enable_fixture_orders();
        let source = GoalSeed::Location(state).insert_in(&mut world, true).unwrap();
        let original = world.goals_mut().get_mut(source).unwrap();
        original.path_attempts = 77;
        let Some(PreparedClone::Copied(copy)) =
            (CloneOrder { goal: Some(source), dispatch_missing: false }).prepare_in(&mut world)
        else {
            panic!("location clone must not run a constructor callback")
        };
        let copied = world.goals().get(copy).unwrap();
        assert_ne!(copied.id, world.goals().get(source).unwrap().id);
        assert_eq!((copied.b1c, copied.path_attempts), (true, 0));
        assert!(matches!(&copied.state,GoalKind::Location(l) if *l==state));
    }

    #[test]
    fn restarting_keeps_the_kind_and_updates_only_the_live_goal() {
        let mut world = World::new();
        let goal = goal_new_in(&mut world, GOAL_GATHER, true, 123);
        update_attempts(world.goals_mut(), goal, 2, Some(71), true);
        update_attempts(world.goals_mut(), goal, -1, None, true);
        let g = goal_base_in(&world, goal).unwrap();
        assert_eq!((g.action, g.path_attempts, g.creation_time), (71, -1, 123));
        dealloc_in(&mut world, goal);
        let other = goal_new_in(&mut world, GOAL_LOCATION, false, 321);
        update_attempts(world.goals_mut(), goal, 42, Some(87), true);
        let g = goal_base_in(&world, other).unwrap();
        assert_eq!((g.action, g.path_attempts), (ACTION_IDLE, 0));
    }

    #[test]
    fn unload_step_refreshes_the_transport_after_reading_the_unit_command() {
        use crate::units::rust_goal::GOAL_UNLOAD_TRANSPORT;
        let mut goals = Goals::new();
        let id = goals.alloc(GOAL_UNLOAD_TRANSPORT, false, 0);
        goals.set_kind_state(id, crate::world::GoalKind::Unload(crate::units::unload::EMPTY));
        assert!(matches!(resolve_dispatch(goals.get(id), GoalAction::UnloadFields), Dispatch::Unload(_)));
        assert!(matches!(resolve_dispatch(goals.get(id), GoalAction::Step), Dispatch::Kind(GOAL_UNLOAD_TRANSPORT)));
        assert!(matches!(
            resolve_dispatch(goals.get(id), GoalAction::Save),
            Dispatch::Archive(GOAL_UNLOAD_TRANSPORT, _)
        ));
    }

    #[test]
    fn dispatch_uses_only_live_initialized_gather_state_before_callbacks() {
        use crate::units::gather::{Gather, GatherRead};

        let mut goals = Goals::new();
        let id = goals.alloc(GOAL_GATHER, false, 0);
        assert!(matches!(resolve_dispatch(goals.get(id), GoalAction::Work), Dispatch::Kind(GOAL_GATHER)));
        goals.set_kind_state(id, crate::world::goal::GoalKind::Gather(Gather::empty()));
        assert!(matches!(resolve_dispatch(goals.get(id), GoalAction::Work), Dispatch::Gather(GatherRead::Work, _)));
        assert!(matches!(resolve_dispatch(goals.get(id), GoalAction::Step), Dispatch::Kind(GOAL_GATHER)));
        let order = GoalOrder::read_in(&goals, id);
        let copy = GoalCall::from_record(id, GoalAction::Clone, goals.get(id));
        goals.remove(id).unwrap();
        let replacement = goals.alloc(GOAL_LOCATION, true, 0);
        assert_eq!(order.base.unwrap().kind, GOAL_GATHER);
        assert!(matches!(order.body, crate::units::rust_goal::BodySnapshot::Gather(_)));
        assert!(matches!(copy.dispatch, Dispatch::Gather(GatherRead::Clone, _)));
        assert!(GoalOrder::read_in(&goals, id).base.is_none());
        assert!(GoalOrder::read_in(&goals, replacement).base.unwrap().b1c);
        assert!(matches!(resolve_dispatch(goals.get(id), GoalAction::Work), Dispatch::Kind(0)));
    }

    #[test]
    fn build_patrol_and_cast_reads_require_matching_live_records() {
        use crate::units::{
            build::{Build, BuildRead, GOAL_BUILD_REPAIR},
            calamity::{CastRead, EMPTY},
            patrol::{Patrol, PatrolRead},
            rust_goal::{GOAL_CAST_CALAMITY, GOAL_PATROL},
        };
        use crate::world::GoalKind;
        let mut goals = Goals::new();
        let build = goals.alloc(GOAL_BUILD_REPAIR, false, 0);
        assert!(matches!(
            resolve_dispatch(goals.get(build), GoalAction::BuildFields),
            Dispatch::Kind(GOAL_BUILD_REPAIR)
        ));
        goals.set_kind_state(build, GoalKind::Build(Build::empty()));
        assert!(matches!(
            resolve_dispatch(goals.get(build), GoalAction::BuildFields),
            Dispatch::Build(BuildRead::BuildFields, _)
        ));
        assert!(matches!(resolve_dispatch(goals.get(build), GoalAction::Step), Dispatch::Kind(GOAL_BUILD_REPAIR)));
        let route = goals.alloc(GOAL_PATROL, false, 0);
        goals.set_kind_state(route, GoalKind::Patrol(Patrol::empty(PatrolGroupId::from_parts(123, 1))));
        let prepared = resolve_dispatch(goals.get(route), GoalAction::PatrolGroup);
        goals.remove(route);
        assert!(
            matches!(prepared,Dispatch::Patrol(PatrolRead::PatrolGroup,p) if p.group_handle()==Some(PatrolGroupId::from_parts(123, 1)))
        );
        assert!(matches!(resolve_dispatch(goals.get(route), GoalAction::PatrolTarget), Dispatch::Kind(0)));
        let cast = goals.alloc(GOAL_CAST_CALAMITY, false, 0);
        goals.set_kind_state(cast, GoalKind::Calamity(EMPTY));
        assert!(matches!(
            resolve_dispatch(goals.get(cast), GoalAction::Location),
            Dispatch::Calamity(CastRead::Location, _)
        ));
        assert!(matches!(
            resolve_dispatch(goals.get(cast), GoalAction::Load),
            Dispatch::Archive(GOAL_CAST_CALAMITY, _)
        ));
    }

    #[test]
    fn location_dispatch_reads_the_point_but_leaves_codec_lookups_live() {
        use crate::units::location::{EeUnitsLocationGoal, LocationRead};

        let mut goals = Goals::new();
        let id = goals.alloc(GOAL_LOCATION, true, 0);
        let location = EeUnitsLocationGoal { location: [2.0, 3.0, 4.0], ..Default::default() };
        goals.set_kind_state(id, crate::world::GoalKind::Location(location));
        assert!(matches!(
            resolve_dispatch(goals.get(id), GoalAction::Destination),
            Dispatch::Location(LocationRead::Destination, point) if point == location
        ));
        let heal = goals.alloc(crate::units::rust_goal::GOAL_HEAL_UNIT, true, 0);
        for action in [GoalAction::Save, GoalAction::Load] {
            let Dispatch::Archive(GOAL_LOCATION, base) = resolve_dispatch(goals.get(id), action) else { panic!() };
            assert_eq!(base.id, goals.get(id).unwrap().id);
            assert!(base.b1c);
            assert!(matches!(
                resolve_dispatch(goals.get(heal), action),
                Dispatch::Archive(crate::units::rust_goal::GOAL_HEAL_UNIT, _)
            ));
        }
    }

    #[test]
    fn retiring_a_move_discards_the_slot_but_a_reference_owner_keeps_its_base() {
        use crate::world::GoalKind;
        let mut goals = Goals::new();
        let movement = goals.alloc(GOAL_LOCATION, false, 0);
        assert!(matches!(retire_in(&mut goals, movement), GoalEffect::Done));
        assert!(goals.get(movement).is_none());
        let empty = goals.alloc(GOAL_GATHER, true, 0);
        assert!(matches!(GoalUpdate::Delete.apply_in(&mut goals, empty), GoalEffect::Done));
        assert!(goals.get(empty).is_none());
        let gather = goals.alloc(GOAL_GATHER, true, 0);
        goals.set_kind_state(gather, GoalKind::Gather(crate::units::gather::Gather::empty()));
        assert!(matches!(retire_in(&mut goals, gather), GoalEffect::Detached(GoalKind::Gather(_))));
        let record = goals.get(gather).unwrap();
        assert!(record.b1c && matches!(record.state, GoalKind::Empty));
        goals.remove(gather);
        let replacement = goals.alloc(2, false, 0);
        assert!(matches!(retire_in(&mut goals, gather), GoalEffect::Done));
        assert!(matches!(retire_in(&mut goals, replacement), GoalEffect::Destroy(2)));
        assert!(goals.get(replacement).is_some());
    }

    #[test]
    fn a_new_goal_is_active_idle_and_numbered() {
        let first = crate::world::game_hooks::with_world_mut(|world| goal_new_in(world, 9, true, 1234));
        let second = crate::world::game_hooks::with_world_mut(|sim_world| goal_new(1, false, sim_world));
        let (f, s) = (
            crate::world::game_hooks::with_world_mut(|sim_world| goal_base(first, sim_world)).unwrap(),
            crate::world::game_hooks::with_world_mut(|sim_world| goal_base(second, sim_world)).unwrap(),
        );
        assert!(
            f.is_active && f.b1c && !f.b1d && f.kind == 9 && f.action == ACTION_IDLE as u32 && f.path_attempts == 0
        );
        assert_eq!(f.creation_time, 1234);
        assert_eq!(s.creation_time, 0, "no physics clock installed");
        assert_eq!(s.id, f.id.wrapping_add(1));
        assert!(!s.b1c && s.kind == 1);
        assert_eq!(ee_units_goal_counter(), s.id);
        assert_eq!(with_goals_mut(Goals::counter_back), f.id);
        with_goals_mut(|goals| goals.set_counter(s.id));
        crate::world::game_hooks::with_world_mut(|sim_world| dealloc(first, sim_world));
        crate::world::game_hooks::with_world_mut(|sim_world| dealloc(second, sim_world));
    }

    #[test]
    fn base_operations_and_the_dump_buffer_work_on_the_supplied_owner() {
        let sim_world = &mut crate::World::new();
        let goal = goal_new(1, true, sim_world);
        let inner = EeUnitsGoalHost::default();
        use super::super::rust_goal::{GoalBase, GoalUpdate};
        let owner = crate::units::rust_goal::TEST_GOAL_OWNER;
        assert!(goal_b1c(goal, sim_world));
        let fields = GoalBase {
            action: 7,
            b1c: false,
            id: 99,
            b1d: true,
            start_time: 5,
            creation_time: 6,
            path_attempts: 4,
            inactive: true,
        };
        GoalUpdate::Restore(fields).apply(goal, sim_world);
        assert!(!goal_base(goal, sim_world).unwrap().is_active);
        assert_eq!(GoalOrder::read_for(owner, goal, sim_world).base.map(GoalBase::from), Some(fields));
        inner.append("goal dump");
        dealloc(goal, sim_world);
        assert_eq!(inner.context.dump.into_inner(), "goal dump");
    }

    /// A file of a byte buffer: each call logged, reads from the front, writes appended.
    #[derive(Default)]
    struct TestFile {
        data: Vec<u8>,
        log: Vec<String>,
    }

    impl TestFile {
        fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
            if self.data.len() < N {
                return None;
            }
            let bytes: [u8; N] = self.data[..N].try_into().ok()?;
            self.data.drain(..N);
            Some(bytes)
        }
    }

    impl GoalFile for TestFile {
        fn is_open(&mut self) -> bool {
            self.log.push("open".into());
            true
        }
        fn write_u32(&mut self, v: u32) -> i32 {
            self.log.push(format!("w u32 {v}"));
            0
        }
        fn write_i32(&mut self, v: i32) -> i32 {
            self.log.push(format!("w i32 {v}"));
            0
        }
        fn write_f32(&mut self, v: f32) -> i32 {
            self.log.push(format!("w f32 {v}"));
            0
        }
        fn write_bool(&mut self, v: bool) -> i32 {
            self.log.push(format!("w bool {v}"));
            0
        }
        fn read_u32(&mut self, v: &mut u32) -> i32 {
            self.log.push("r u32".into());
            self.take::<4>().map_or(0x12, |b| {
                *v = u32::from_le_bytes(b);
                0
            })
        }
        fn read_i32(&mut self, v: &mut i32) -> i32 {
            self.log.push("r i32".into());
            self.take::<4>().map_or(0x12, |b| {
                *v = i32::from_le_bytes(b);
                0
            })
        }
        fn read_f32(&mut self, v: &mut f32) -> i32 {
            self.log.push("r f32".into());
            self.take::<4>().map_or(0x12, |b| {
                *v = f32::from_le_bytes(b);
                0
            })
        }
        fn read_bool(&mut self, v: &mut bool) -> i32 {
            self.log.push("r bool".into());
            self.take::<1>().map_or(0x12, |b| {
                *v = b[0] != 0;
                0
            })
        }
    }

    #[test]
    fn combat_fields_retain_wire_width_and_failed_read_values() {
        use crate::combat::goal_objects::{load_point, save_point};
        let mut f = TestFile::default();
        assert_eq!(f.write_u32(u32::MAX), 0);
        assert_eq!(f.write_i32(-2), 0);
        assert_eq!(save_point(&mut f, [1.5f32, 2.5, -3.0].map(f32::to_bits)), 0);
        assert_eq!(f.write_bool(true), 0);
        assert_eq!(
            f.log,
            [
                "w u32 4294967295",
                "w i32 -2",
                "open",
                "w f32 1.5",
                "open",
                "w f32 2.5",
                "open",
                "w f32 -3",
                "w bool true"
            ]
        );
        f.data = [0xffu8, 0xff, 0xff, 0xff, 0xfe, 0xff, 0xff, 0xff].to_vec();
        let mut raw = 0;
        assert_eq!(f.read_u32(&mut raw), 0);
        assert_eq!(raw, u32::MAX);
        let mut signed = 0;
        assert_eq!(f.read_i32(&mut signed), 0);
        assert_eq!(signed, -2);
        f.data.push(3);
        let mut flag = false;
        assert_eq!(f.read_bool(&mut flag), 0);
        assert!(flag);
        assert_eq!(f.read_bool(&mut flag), 0x12);
        assert!(flag);
        assert_eq!(f.read_i32(&mut signed), 0x12);
        assert_eq!(signed, -2);
        let mut point = [0, 1, 2];
        f.data.extend_from_slice(&2.5f32.to_le_bytes());
        assert_eq!(load_point(&mut f, &mut point), 0x12);
        assert_eq!(point, [2.5f32.to_bits(), 1, 2]);
    }

    #[test]
    fn explore_goal_step_runs_isolated_on_independent_worlds_with_equal_ids() {
        use crate::astar::cm::EeAStarCmTable;
        use crate::astar::continent_grid::TilePoint;
        struct Owner(std::sync::Mutex<World>);
        impl crate::world::game_hooks::GameWorld for Owner {
            fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&World)) {
                f(&self.0.try_lock().expect("no outstanding goal world borrow"));
            }
            fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut World)) {
                f(&mut self.0.try_lock().expect("no outstanding goal world borrow"));
            }
        }
        const CONTINENT: crate::ids::AreaHandle = crate::ids::AreaHandle::fixture(0xc201);
        let make_world = |target: TilePoint| {
            let cell = Owner(std::sync::Mutex::new(World::new()));
            let owner: &dyn crate::world::game_hooks::GameWorld = &cell;
            let (goal, unit) = owner.update(|w| {
                w.goals_mut().enable_fixture_orders();
                let goal = GoalSeed::Explore.insert_in(w, true).unwrap();
                let mut cont = Box::<crate::astar::objects::EeAStarContinentObj>::default();
                cont.rec.id = 1;
                cont.rec.category = 1;
                cont.base.tiles.set.create(&[target]);
                w.areas_mut().insert_continent_for_test(CONTINENT, cont);
                {
                    let rec = crate::astar::world_view::install_manager(w);
                    rec.width = 8;
                    rec.height = 8;
                    rec.continent_ids = Some(vec![1u16; 64].into_boxed_slice());
                    rec.tables_mut().tables[EeAStarCmTable::Continents as usize] = vec![None, Some(CONTINENT)];
                }
                let pid = crate::ids::PlayerId::new(1).unwrap();
                let mut player = Box::new(crate::world::Player::new());
                player.rts.mPlayerID = 1;
                player.rts.mSeesAll = true;
                w.set_player(pid, player);
                let cid = crate::ids::ClassId::new(0);
                let mut cls = crate::world::UnitClass::new();
                cls.fields.mFamily = 1;
                w.unit_classes_mut().insert(cid, cls);
                let mut u = Box::new(crate::world::Unit::new(true));
                u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
                u.rts.mPlayer = Some(pid);
                u.rts.mTileX = 2;
                u.rts.mTileY = 3;
                u.unit.mUnitClass = Some(cid);
                u.complex.mGoalState = Some(goal);
                u.complex.mCommand = Some(crate::units::script::fixture_command(w, 11002));
                let (uid, uh) = w.units_mut().insert(u, true);
                w.units_mut().get_mut(uid).unwrap().unit.mComplexUnit = Some(uid);
                (goal, uh)
            });
            (cell, goal, unit)
        };
        let (first_cell, goal_a, unit_a) = make_world(TilePoint { x: 19, y: 23 });
        let (second_cell, goal_b, unit_b) = make_world(TilePoint { x: 61, y: 67 });
        assert_eq!(goal_a, goal_b);
        let first: &dyn crate::world::game_hooks::GameWorld = &first_cell;
        let second: &dyn crate::world::game_hooks::GameWorld = &second_cell;

        let prepared_a = first.inspect(|w| GoalLink::read(w, Some(goal_a)).prepare(GoalAction::Step));
        first.update(|sim_world| {
            prepared_a.invoke_in(first, GoalArgs::Unit(crate::ids::UnitHandle::from_u64(unit_a)), sim_world)
        });
        second.update(|sim_world| {
            invoke_in(
                second,
                goal_b,
                GoalAction::Step,
                GoalArgs::Unit(crate::ids::UnitHandle::from_u64(unit_b)),
                sim_world,
            )
        });

        let mut io_a = EeUnitsGoalIo::default();
        let mut io_b = EeUnitsGoalIo::default();
        first.update(|sim_world| {
            invoke_io_in(first, goal_a, GoalAction::ExploreTile, GoalArgs::None, &mut io_a, sim_world)
        });
        second.update(|sim_world| {
            invoke_io_in(second, goal_b, GoalAction::ExploreTile, GoalArgs::None, &mut io_b, sim_world)
        });
        assert_eq!((io_a.i[0], io_a.i[1]), (19, 23));
        assert_eq!((io_b.i[0], io_b.i[1]), (61, 67));
    }

    #[test]
    fn goal_reads_dispatch_clones_and_deletions_stay_isolated_across_equal_handles() {
        let sim_world = &mut crate::World::new();
        use crate::units::goal_calls::{
            explore_in, gather_in, goal_location_point_any_in, goal_location_yaw_any_in, goal_new_location_in,
            location_goal_of_in, location_goal_set_point_in, new_load_in, patrol_in, set_group_movement_in,
            set_path_attempts_in,
        };
        use crate::units::load::{is_valid_in, load_unit_tile_in, GOAL_LOAD_TRANSPORT};
        use crate::units::location::EeUnitsLocationGoal;
        use crate::units::patrol_group::new_group_in;

        struct Owner(std::sync::Mutex<World>);
        impl crate::world::game_hooks::GameWorld for Owner {
            fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&World)) {
                f(&self.0.try_lock().expect("no outstanding goal world borrow"));
            }
            fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut World)) {
                f(&mut self.0.try_lock().expect("no outstanding goal world borrow"));
            }
        }

        let seed_world = |offset: i32| {
            let cell = Owner(std::sync::Mutex::new(World::new()));
            let owner: &dyn crate::world::game_hooks::GameWorld = &cell;
            let handles = owner.update(|w| {
                w.goals_mut().enable_fixture_orders();
                let cid = crate::ids::ClassId::new(0);
                let mut cls = crate::world::UnitClass::new();
                cls.fields.mLoadRange = 2.0 + offset as f32;
                w.unit_classes_mut().insert(cid, cls);
                let mut insert_unit = |unit_id: u32, tx: i32, ty: i32| {
                    let mut u = Box::new(crate::world::Unit::new(true));
                    u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
                    u.rts.mUnitID = unit_id;
                    u.rts.mTileX = tx;
                    u.rts.mTileY = ty;
                    u.unit.mUnitClass = Some(cid);
                    let (id, handle) = w.units_mut().insert(u, true);
                    w.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
                    handle
                };
                let resource = insert_unit(100 + offset as u32, 3 + offset, 4 + offset);
                let storage = insert_unit(200 + offset as u32, 7 + offset, 8 + offset);
                let alt_storage = insert_unit(300 + offset as u32, 11 + offset, 12 + offset);
                let transport = insert_unit(400 + offset as u32, 15 + offset, 16 + offset);
                let passenger = insert_unit(500 + offset as u32, 17 + offset, 18 + offset);
                let extra = insert_unit(600 + offset as u32, 19 + offset, 20 + offset);
                let route = new_group_in(w.patrol_groups_mut());
                (resource, storage, alt_storage, transport, passenger, extra, route)
            });
            (cell, handles)
        };

        let (first_cell, (res_a, sto_a, alt_a, tr_a, pax_a, extra_a, route_a)) = seed_world(1);
        let (second_cell, (res_b, sto_b, alt_b, tr_b, pax_b, extra_b, route_b)) = seed_world(40);
        let first: &dyn crate::world::game_hooks::GameWorld = &first_cell;
        let second: &dyn crate::world::game_hooks::GameWorld = &second_cell;

        // Ambient thread-local world remains untouched while two independent worlds allocate identical handles.
        let loc_a = first.update(|sim_world| {
            goal_new_location_in(
                first,
                true,
                EeUnitsLocationGoal { location: [1.0, 2.0, 3.0], yaw: 0.25, forced_move: true, ..Default::default() },
                sim_world,
            )
        });
        let loc_b = second.update(|sim_world| {
            goal_new_location_in(
                second,
                false,
                EeUnitsLocationGoal { location: [9.0, 8.0, 7.0], yaw: 1.5, auto_waypoint: true, ..Default::default() },
                sim_world,
            )
        });
        assert_eq!(loc_a, loc_b);
        assert_eq!(goal_base(loc_a, sim_world), None);

        let gather_a = first.update(|sim_world| {
            gather_in(first, true, UnitHandle::from_u64(res_a), UnitHandle::from_u64(sto_a), sim_world)
        });
        let gather_b = second.update(|sim_world| {
            gather_in(second, false, UnitHandle::from_u64(res_b), UnitHandle::from_u64(sto_b), sim_world)
        });
        assert_eq!(gather_a, gather_b);

        let mut list_a = vec![UnitHandle::from_u64(pax_a).unwrap()];
        let mut list_b = vec![UnitHandle::from_u64(pax_b).unwrap()];
        let load_a = first.update(|sim_world| {
            new_load_in(first, GOAL_LOAD_TRANSPORT, true, UnitHandle::from_u64(tr_a), &mut list_a, sim_world)
        });
        let load_b = second.update(|sim_world| {
            new_load_in(second, GOAL_LOAD_TRANSPORT, false, UnitHandle::from_u64(tr_b), &mut list_b, sim_world)
        });
        assert_eq!(load_a, load_b);

        let patrol_a = first.update(|sim_world| {
            patrol_in(first, true, PatrolGroupId::from_raw(route_a), UnitHandle::from_u64(res_a), sim_world)
        });
        let patrol_b = second.update(|sim_world| {
            patrol_in(second, false, PatrolGroupId::from_raw(route_b), UnitHandle::from_u64(res_b), sim_world)
        });
        assert_eq!(patrol_a, patrol_b);

        let explore_a = first.update(|sim_world| explore_in(first, true, sim_world));
        let explore_b = second.update(|sim_world| explore_in(second, false, sim_world));
        assert_eq!(explore_a, explore_b);

        // Reads and direct world mutations remain strictly scoped to the target World.
        first.update(|w| {
            set_group_movement_in(w, loc_a, true);
            location_goal_set_point_in(w, loc_a, [4.5, 5.5, 6.5]);
            set_path_attempts_in(w, loc_a, 2);
        });
        first.inspect(|w| {
            assert!(goal_b1c_in(w, loc_a));
            assert_eq!(goal_path_attempts_in(w, loc_a), 2);
            assert_eq!(location_goal_of_in(w, loc_a).location, [4.5, 5.5, 6.5]);
            assert!(location_goal_of_in(w, loc_a).group_movement);
            assert_eq!(goal_location_yaw_any_in(w, loc_a), 0.25);
            assert_eq!(gather_units_in(w, gather_a), (UnitHandle::from_u64(res_a), UnitHandle::from_u64(sto_a)));
            assert!(!is_valid_in(w, load_a));
            assert_eq!(load_unit_tile_in(w, load_a), [0, 0]);
        });
        second.inspect(|w| {
            assert!(!goal_b1c_in(w, loc_b));
            assert_eq!(goal_path_attempts_in(w, loc_b), 0);
            assert_eq!(goal_location_point_any_in(w, loc_b).x, 9.0);
            assert!(!location_goal_of_in(w, loc_b).group_movement);
            assert_eq!(goal_location_yaw_any_in(w, loc_b), 1.5);
            assert_eq!(gather_units_in(w, gather_b), (UnitHandle::from_u64(res_b), UnitHandle::from_u64(sto_b)));
        });

        // Dispatch mutations through invoke_in / invoke_io_in touch only the specified owner.
        first.update(|sim_world| {
            invoke_in(
                first,
                gather_a,
                GoalAction::GatherSetStorage,
                GoalArgs::Unit(crate::ids::UnitHandle::from_u64(alt_a)),
                sim_world,
            )
        });
        first.update(|sim_world| {
            invoke_in(
                first,
                load_a,
                GoalAction::LoadAddUnit,
                GoalArgs::Unit(crate::ids::UnitHandle::from_u64(extra_a)),
                sim_world,
            )
        });
        let mut tile_io = EeUnitsGoalIo::default();
        tile_io.i[0] = 13;
        tile_io.i[1] = 29;
        first.update(|sim_world| {
            invoke_io_in(first, explore_a, GoalAction::ExploreSetTile, GoalArgs::None, &mut tile_io, sim_world)
        });
        tile_io.i[0] = 71;
        tile_io.i[1] = 83;
        second.update(|sim_world| {
            invoke_io_in(second, explore_b, GoalAction::ExploreSetTile, GoalArgs::None, &mut tile_io, sim_world)
        });
        let _ = alt_b;
        let _ = extra_b;

        first.inspect(|w| {
            assert_eq!(gather_units_in(w, gather_a), (UnitHandle::from_u64(res_a), UnitHandle::from_u64(alt_a)))
        });
        second.inspect(|w| {
            assert_eq!(gather_units_in(w, gather_b), (UnitHandle::from_u64(res_b), UnitHandle::from_u64(sto_b)))
        });
        first.inspect(|w| assert_eq!(crate::units::load::passengers_in(w, load_a).len(), 2));
        second.inspect(|w| assert_eq!(crate::units::load::passengers_in(w, load_b).len(), 1));
        assert_eq!(
            first.update(|sim_world| invoke_in(first, patrol_a, GoalAction::PatrolTarget, GoalArgs::None, sim_world))
                as u64,
            res_a
        );
        assert_eq!(
            second.update(|sim_world| invoke_in(second, patrol_b, GoalAction::PatrolTarget, GoalArgs::None, sim_world))
                as u64,
            res_b
        );

        let mut out_a = EeUnitsGoalIo::default();
        let mut out_b = EeUnitsGoalIo::default();
        first.update(|sim_world| {
            invoke_io_in(first, explore_a, GoalAction::ExploreTile, GoalArgs::None, &mut out_a, sim_world)
        });
        second.update(|sim_world| {
            invoke_io_in(second, explore_b, GoalAction::ExploreTile, GoalArgs::None, &mut out_b, sim_world)
        });
        assert_eq!((out_a.i[0], out_a.i[1]), (13, 29));
        assert_eq!((out_b.i[0], out_b.i[1]), (71, 83));

        // Cloning both seed-copied and reference-owning goals stays isolated per owner.
        let loc_copy_a = first.update(|sim_world| clone_goal_in(first, loc_a, sim_world));
        let loc_copy_b = second.update(|sim_world| clone_goal_in(second, loc_b, sim_world));
        assert_eq!(loc_copy_a, loc_copy_b);
        let gather_copy_a = first.update(|sim_world| clone_goal_in(first, gather_a, sim_world));
        let gather_copy_b = second.update(|sim_world| clone_goal_in(second, gather_b, sim_world));
        assert_eq!(gather_copy_a, gather_copy_b);
        first.inspect(|w| {
            assert_eq!(location_goal_of_in(w, loc_copy_a).location, [4.5, 5.5, 6.5]);
            assert_eq!(gather_units_in(w, gather_copy_a), (UnitHandle::from_u64(res_a), UnitHandle::from_u64(alt_a)));
        });
        second.inspect(|w| {
            assert_eq!(location_goal_of_in(w, loc_copy_b).location, [9.0, 8.0, 7.0]);
            assert_eq!(gather_units_in(w, gather_copy_b), (UnitHandle::from_u64(res_b), UnitHandle::from_u64(sto_b)));
        });

        // Deleting in the first world retires only that world's goals, leaving equal handles in the second world live.
        let made = [loc_a, gather_a, load_a, patrol_a, explore_a];
        for g in made.into_iter().chain([loc_copy_a, gather_copy_a].into_iter().flatten()) {
            first.update(|sim_world| goal_delete_in(first, g, sim_world));
        }
        first.inspect(|w| assert_eq!(w.goals().len(), 0));
        second.inspect(|w| {
            assert_eq!(w.goals().len(), 7);
            assert_eq!(goal_kind_at_in(w, gather_b), GOAL_GATHER);
            assert_eq!(gather_units_in(w, gather_b), (UnitHandle::from_u64(res_b), UnitHandle::from_u64(sto_b)));
        });
    }

    #[test]
    fn unit_queues_and_goal_geometry_run_isolated_across_two_game_worlds() {
        let sim_world = &mut crate::World::new();
        use crate::units::goal_calls::{
            goal_location_point_any_in, goal_location_yaw_any_in, goal_new_location_in, goal_set_location_point_any_in,
            location_goal_of_in, location_goal_point_in, location_goal_set_point_for, set_group_movement_for,
            set_path_attempts_for,
        };
        use crate::units::goals::{
            queued_goal_in, unit_drop_finished_goals_in, unit_drop_unsuited_goals_in, unit_queue_goal_in,
            unit_set_goal_in, EeUnitsGoalQueue, QueueEntry,
        };
        use crate::units::location::EeUnitsLocationGoal;

        struct Owner(std::sync::Mutex<World>);
        impl crate::world::game_hooks::GameWorld for Owner {
            fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&World)) {
                f(&self.0.try_lock().expect("no outstanding goal world borrow"));
            }
            fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut World)) {
                f(&mut self.0.try_lock().expect("no outstanding goal world borrow"));
            }
        }

        let make_world = |pos: [f32; 3]| {
            let cell = Owner(std::sync::Mutex::new(World::new()));
            let owner: &dyn crate::world::game_hooks::GameWorld = &cell;
            let unit = owner.update(|w| {
                w.goals_mut().enable_fixture_orders();
                let cid = crate::ids::ClassId::new(0);
                let mut cls = crate::world::UnitClass::new();
                cls.fields.mCategory = 1;
                w.unit_classes_mut().insert(cid, cls);
                let mut u = Box::new(crate::world::Unit::new(true));
                u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
                u.unit.mUnitClass = Some(cid);
                u.physical_model.location.m[0][3] = pos[0];
                u.physical_model.location.m[1][3] = pos[1];
                u.physical_model.location.m[2][3] = pos[2];
                let (id, handle) = w.units_mut().insert(u, true);
                let u_mut = w.units_mut().get_mut(id).unwrap();
                u_mut.unit.mComplexUnit = Some(id);
                u_mut.push_owned_goal_queue(Box::new(EeUnitsGoalQueue {
                    unit: UnitHandle::from_u64(handle),
                    ..Default::default()
                }));
                handle
            });
            (cell, unit)
        };

        let (cell_a, unit_a) = make_world([10.0, 20.0, 3.0]);
        let (cell_b, unit_b) = make_world([50.0, 60.0, 7.0]);
        let first: &dyn crate::world::game_hooks::GameWorld = &cell_a;
        let second: &dyn crate::world::game_hooks::GameWorld = &cell_b;

        let auto_a = first.update(|sim_world| {
            goal_new_location_in(
                first,
                false,
                EeUnitsLocationGoal { location: [1.0, 2.0, 0.0], auto_waypoint: true, ..Default::default() },
                sim_world,
            )
        });
        let auto_b = second.update(|sim_world| {
            goal_new_location_in(
                second,
                false,
                EeUnitsLocationGoal { location: [8.0, 9.0, 0.0], auto_waypoint: true, ..Default::default() },
                sim_world,
            )
        });
        assert_eq!(auto_a, auto_b);
        // Global TLS world stays untouched.
        assert_eq!(goal_base(auto_a, sim_world), None);

        let dest_a = first.update(|sim_world| {
            goal_new_location_in(
                first,
                true,
                EeUnitsLocationGoal { location: [11.0, 22.0, 33.0], yaw: 0.5, ..Default::default() },
                sim_world,
            )
        });
        let dest_b = second.update(|sim_world| {
            goal_new_location_in(
                second,
                true,
                EeUnitsLocationGoal { location: [77.0, 88.0, 99.0], yaw: 1.25, ..Default::default() },
                sim_world,
            )
        });
        assert_eq!(dest_a, dest_b);

        first.update(|sim_world| set_path_attempts_for(first, dest_a, 3, sim_world));
        first.update(|sim_world| set_group_movement_for(first, dest_a, true, sim_world));
        first.update(|sim_world| location_goal_set_point_for(first, dest_a, [12.0, 23.0, 34.0], sim_world));
        second.update(|world| goal_set_location_point_any_in(world, dest_b, [78.0, 89.0, 90.0]));

        assert_eq!(first.inspect(|world| location_goal_of_in(world, dest_a)).location, [12.0, 23.0, 34.0]);
        assert!(first.inspect(|world| location_goal_of_in(world, dest_a)).group_movement);
        assert_eq!(second.inspect(|world| location_goal_point_in(world, dest_b)).x, 78.0);
        first.inspect(|world| {
            assert_eq!(goal_location_point_any_in(world, dest_a).y, 23.0);
            assert_eq!(goal_location_yaw_any_in(world, dest_a), 0.5);
        });
        assert_eq!(second.inspect(|world| goal_location_yaw_any_in(world, dest_b)), 1.25);

        first.update(|sim_world| {
            unit_set_goal_in(first, unit_a, QueueEntry { index: 0, goal: Some(auto_a) }, false, sim_world)
        });
        first.update(|sim_world| {
            unit_queue_goal_in(first, unit_a, QueueEntry { index: 0, goal: Some(dest_a) }, sim_world)
        });
        second.update(|sim_world| {
            unit_set_goal_in(second, unit_b, QueueEntry { index: 0, goal: Some(auto_b) }, false, sim_world)
        });
        second.update(|sim_world| {
            unit_queue_goal_in(second, unit_b, QueueEntry { index: 0, goal: Some(dest_b) }, sim_world)
        });

        assert_eq!(first.update(|sim_world| queued_goal_in(unit_a, 0, sim_world)), Some(auto_a));
        assert_eq!(second.update(|sim_world| queued_goal_in(unit_b, 0, sim_world)), Some(auto_b));

        let call = first.update(|sim_world| {
            GoalCall::queued(first, UnitHandle::from_u64(unit_a).unwrap(), (0, 1), GoalAction::Checksum, sim_world)
        });
        assert_eq!(call.goal, Some(dest_a));
        assert_eq!(
            first.update(|sim_world| call.invoke_in(first, GoalArgs::None, sim_world)),
            first.update(|sim_world| invoke_in(first, dest_a, GoalAction::Checksum, GoalArgs::None, sim_world))
        );
        assert_eq!(
            second
                .update(|sim_world| GoalCall::queued(
                    second,
                    UnitHandle::from_u64(unit_b).unwrap(),
                    (1, 0),
                    GoalAction::Abandon,
                    sim_world
                ))
                .goal,
            None
        );
        assert_eq!(
            second
                .update(|sim_world| GoalCall::queued(
                    second,
                    UnitHandle::from_u64(unit_b).unwrap(),
                    (0, 2),
                    GoalAction::Abandon,
                    sim_world
                ))
                .goal,
            None
        );

        // Location goals always suit; drop_unsuited_goals_in preserves them on `first` without touching `second`.
        first.update(|sim_world| unit_drop_unsuited_goals_in(first, unit_a, 0, sim_world));
        assert_eq!(first.update(|sim_world| queued_goal_in(unit_a, 0, sim_world)), Some(auto_a));

        // Dropping finished auto-waypoints on `first` pops `auto_a` and starts `dest_a`, leaving `second` on `auto_b`.
        first.update(|sim_world| unit_drop_finished_goals_in(first, unit_a, false, sim_world));
        assert_eq!(first.update(|sim_world| queued_goal_in(unit_a, 0, sim_world)), Some(dest_a));
        assert_eq!(second.update(|sim_world| queued_goal_in(unit_b, 0, sim_world)), Some(auto_b));
        first.inspect(|w| assert!(goal_base_in(w, auto_a).is_none()));
        second.inspect(|w| assert!(goal_base_in(w, auto_b).is_some()));
    }
}
