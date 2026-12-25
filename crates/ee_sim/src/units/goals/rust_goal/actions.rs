//! The goals' actions by number, and the call into a goal.

use super::*;
use crate::save_versions::{SaveFeature, SaveVersion};

/// Goal bodies shared by unit and combat kinds. Kind identifiers remain
/// part of saved games. These requests never cross the file boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoalAction {
    Destroy,
    /// `b`: the base goal's `GetB1C()`; the new goal's handle
    Clone,
    Dump,
    Checksum,
    DebugLine,
    /// `io.f`: the location
    Location,
    /// `a`: the unit; `io.f`: the destination (the unit's active group told)
    Destination,
    StartAction,
    SetOwner,
    Step,
    Load,
    /// `a`, `b`: the save's major and minor version
    Save,
    Repair,
    Start,
    /// `a`: the unit, `b`: the event; 0 or 1
    Evaluate,
    /// `a`: the old complex unit, `b`: the new one, `io.i[0]` the unit whose goal it is
    ReplaceUnit,
    /// `GetMaxPathAttempts` (the base goal's 3 but for the unload's 9)
    MaxPathAttempts,
    /// `a`: the unit; `Suits` (true but for the unload)
    Suits,
    /// `a`: the unit; `AddCreatedUnit` and `Abandon` (the base goal's do nothing)
    AddCreatedUnit,
    Abandon,
    /// a patrol: `a` the group (0: a new empty one), `b` the point
    NewPatrol,
    PatrolSetGroup,
    PatrolNewEmpty,
    /// a cast: `a` the source, `b` the target, `io.i` the tile x, y and the technology
    NewCalamity,
    /// `io.f`: where the calamity goes
    CalamityTargetLocation,
    NewExplore,
    /// `io.i`: the tile x, y (out; in for the set)
    ExploreTile,
    ExploreSetTile,
    /// an unload: `a` the transport, `io.i` the tile
    NewUnload,
    UnloadSetTransport,
    UnloadCanUnload,
    /// `a`: a unit to load (referenced, unless listed)
    LoadAddUnit,

    /// `a`: the unit; `Work` (the base goal's does nothing)
    Work,
    /// `a`: the unit; `PathTaken` (the base goal's does nothing)
    PathTaken,
    /// a build/repair goal: `a` the player, `b` the building
    NewBuild,
    /// a gather goal: `a` the resource, `b` the storage
    NewGather,
    GatherSetStorage,
    /// `a`: the unit; `FindGatherSpot`
    GatherFindSpot,
    /// a location goal: `io.f` the location and yaw, `io.i` the forced-move, facing, auto-waypoint flags and the group
    /// path state (no group movement)
    NewLocation,
    /// `a`: the unit; `FaceYaw` (0 or 1)
    FaceYaw,

    /// a new attack on the ground at `io.f`
    NewGround,
    /// Attack target `b` with unit `a`.
    NewAttack {
        convert: bool,
    },
    /// `SetTarget(a)`, `RetargetGatePart`
    SetTarget,
    RetargetGate,
    /// Heal unit `a`.
    NewHeal,
}

/// What an action on a goal is done with: each action reads the form its caller makes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum GoalArgs {
    /// The action needs nothing but the goal.
    #[default]
    None,
    /// The unit that runs the goal, or the one the goal gets.
    Unit(Option<UnitHandle>),
    /// Two units in the order the action names them: attacker and target, resource and storage.
    Units(Option<UnitHandle>, Option<UnitHandle>),
    /// A trigger asked about the unit that runs the goal.
    Event(Option<UnitHandle>, EEUnitTriggerID),
    /// `old` became `new`; `owner` is the unit whose queue holds the goal.
    Replace { old: Option<UnitHandle>, new: Option<UnitHandle>, owner: Option<UnitHandle> },
    /// A building to build or repair for a player.
    Site { player: Option<PlayerHandle>, building: Option<UnitHandle> },
    /// A patrol's route and the point it goes to first.
    Route { group: Option<PatrolGroupId>, point: Option<UnitHandle> },
    /// A save's major and minor version.
    Version(u32, u32),
    /// The new goal's construction argument.
    Copy(bool),
}

impl GoalArgs {
    /// The unit that runs the goal, or the first unit of a pair.
    pub fn unit(self) -> Option<UnitHandle> {
        match self {
            Self::Unit(unit) | Self::Units(unit, _) | Self::Event(unit, _) => unit,
            _ => None,
        }
    }
    pub fn units(self) -> (Option<UnitHandle>, Option<UnitHandle>) {
        match self {
            Self::Units(first, second) => (first, second),
            _ => (self.unit(), None),
        }
    }
    /// The trigger asked about: `kTriggerInvalid`, which nothing answers, for an action that asks none.
    pub fn event(self) -> EEUnitTriggerID {
        match self {
            Self::Event(_, event) => event,
            _ => EEUnitTriggerID::kTriggerInvalid,
        }
    }
    /// The old unit, the new one and the goal's owner.
    pub fn replace(self) -> [Option<UnitHandle>; 3] {
        match self {
            Self::Replace { old, new, owner } => [old, new, owner],
            _ => [None; 3],
        }
    }
    pub fn site(self) -> (Option<PlayerHandle>, Option<UnitHandle>) {
        match self {
            Self::Site { player, building } => (player, building),
            _ => (None, None),
        }
    }
    pub fn route(self) -> (Option<PatrolGroupId>, Option<UnitHandle>) {
        match self {
            Self::Route { group, point } => (group, point),
            _ => (None, None),
        }
    }
    pub fn version(self) -> (u32, u32) {
        match self {
            Self::Version(major, minor) => (major, minor),
            _ => (0, 0),
        }
    }
    pub fn copy(self) -> bool {
        matches!(self, Self::Copy(true))
    }
}

/// One body of a Rust goal: `op` (`GoalAction`) on the goal object `goal` of kind `kind` (`a`, `b`, `io` as
/// the operation takes them); its result (a handle, a status, a checksum or a flag; 0 otherwise).
///
/// Safe internal dispatch for all Rust goal kinds (units + combat).
pub(in crate::units) fn run_goal_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    dispatch: (GoalAction, Option<EEUnitGoalKind>),
    goal: Option<GoalId>,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    host: &dyn GoalContext,
    sim_world: &mut crate::World,
) -> i64 {
    let h = OpHost::with_owner(host, owner);
    if matches!(dispatch.0, GoalAction::Save | GoalAction::Load) {
        let base = goal_obj::GoalOrder::read_for(owner, goal, sim_world).base.map(GoalBase::from).unwrap_or_default();
        return run_record_in(h, dispatch, goal, args, io, base, sim_world);
    }
    run_kind_in(h, dispatch, goal, args, io, sim_world)
}

/// Only the base is captured before the stream callbacks. The kind-specific
/// body resolves its own live state after the final base field has transferred.
pub(in crate::units) fn run_record_in(
    mut h: OpHost<'_>,
    dispatch: (GoalAction, Option<EEUnitGoalKind>),
    goal: Option<GoalId>,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    base: GoalBase,
    sim_world: &mut crate::World,
) -> i64 {
    let owner = h.owner;
    let version = args.version();
    if dispatch.1 == Some(EEUnitGoalKind::kGoalHealUnit) && !SaveVersion::from(version).has(SaveFeature::HealGoals) {
        return run_kind_in(h, dispatch, goal, args, io, sim_world);
    }
    if dispatch.0 == GoalAction::Save {
        let result = base_save(&mut h, version.0, version.1, &base);
        if result != 0 {
            return i64::from(result);
        }
    } else {
        let mut fields = base;
        let result = base_load(&mut h, version.0, version.1, &mut fields);
        let restored = GoalUpdate::Restore(fields).apply_for(owner, goal, sim_world);
        let GoalEffect::Restored(start) = restored else { unreachable!("base field restoration returns the body") };
        if result != 0 {
            return i64::from(result);
        }
        let Some(goal) = goal else { return run_kind_in(h, dispatch, None, args, io, sim_world) };
        match (dispatch.1, start) {
            (Some(EEUnitGoalKind::kGoalExplore), BodySnapshot::Explore(search)) => {
                return i64::from(crate::units::explore::load_state(search, goal, &mut h, sim_world));
            }
            (Some(EEUnitGoalKind::kGoalUnloadTransport), BodySnapshot::Unload(u)) => {
                return u.run_in(owner, GoalAction::Load, goal, args, io, &mut h, sim_world)
            }
            (Some(EEUnitGoalKind::kGoalBuildRepair), BodySnapshot::Build(b)) => {
                return i64::from(crate::units::build::load_state(b, goal, version, &mut h, sim_world))
            }
            (Some(EEUnitGoalKind::kGoalCastCalamity), BodySnapshot::Calamity(c)) => {
                return i64::from(crate::units::calamity::load_state(c, goal, &mut h, sim_world))
            }
            (Some(EEUnitGoalKind::kGoalGather), BodySnapshot::Gather(g)) => {
                return i64::from(crate::units::gather::load_state(g, goal, &mut h, sim_world))
            }
            (Some(EEUnitGoalKind::kGoalLocation), BodySnapshot::Location(l)) => {
                return i64::from(crate::units::location::load_state(l, goal, version, &mut h, sim_world))
            }
            _ => {}
        }
    }
    run_kind_in(h, dispatch, goal, args, io, sim_world)
}

fn run_kind_in(
    mut h: OpHost<'_>,
    dispatch: (GoalAction, Option<EEUnitGoalKind>),
    goal: Option<GoalId>,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    sim_world: &mut crate::World,
) -> i64 {
    let (op, kind) = dispatch;
    let owner = h.owner;
    // The attack goal's handler answers for a goal that is gone.
    let kind = kind.unwrap_or(EEUnitGoalKind::kGoalAttackUnit);
    if !matches!(
        kind,
        EEUnitGoalKind::kGoalLocation
            | EEUnitGoalKind::kGoalPatrol
            | EEUnitGoalKind::kGoalCastCalamity
            | EEUnitGoalKind::kGoalExplore
            | EEUnitGoalKind::kGoalUnloadTransport
            | EEUnitGoalKind::kGoalLoadTransport
            | EEUnitGoalKind::kGoalLoadGarrison
            | EEUnitGoalKind::kGoalBuildRepair
            | EEUnitGoalKind::kGoalGather
    ) {
        return crate::combat::goal_dispatch::run_combat_goal(owner, (op, kind), goal, args, io, h.host, sim_world);
    }
    let Some(goal) = goal else { return 0 };
    // the base goal's answers for the classes that keep them
    if kind != EEUnitGoalKind::kGoalUnloadTransport
        && kind != EEUnitGoalKind::kGoalLoadTransport
        && kind != EEUnitGoalKind::kGoalLoadGarrison
        && kind != EEUnitGoalKind::kGoalBuildRepair
        && kind != EEUnitGoalKind::kGoalGather
    {
        match op {
            GoalAction::MaxPathAttempts => return 3,
            GoalAction::Suits => return 1,
            _ => {}
        }
    }
    match kind {
        EEUnitGoalKind::kGoalLocation => crate::units::location::body(op, goal, args, io, &mut h, sim_world),
        EEUnitGoalKind::kGoalPatrol => crate::units::patrol::body(op, goal, args, io, &mut h, sim_world),
        EEUnitGoalKind::kGoalCastCalamity => crate::units::calamity::body(op, goal, args, io, &mut h, sim_world),
        EEUnitGoalKind::kGoalExplore => crate::units::explore::body(op, goal, args, io, &mut h, sim_world),
        EEUnitGoalKind::kGoalUnloadTransport => {
            crate::units::unload::body_in(owner, op, goal, args, io, &mut h, sim_world)
        }
        EEUnitGoalKind::kGoalLoadTransport | EEUnitGoalKind::kGoalLoadGarrison => {
            crate::units::load::body(op, kind, goal, args, io, &mut h, sim_world)
        }
        EEUnitGoalKind::kGoalBuildRepair => crate::units::build::body(op, goal, args, io, &mut h, sim_world),
        EEUnitGoalKind::kGoalGather => crate::units::gather::body(op, goal, args, io, &mut h, sim_world),
        _ => 0,
    }
}
