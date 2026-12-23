//! The location goal whole in Rust (RUST_PLAN R5b.4, the twenty-first round; was `EEUGLocation`
//! 0x227621..0x227de8): an `EEUGRust` of kind `kGoalLocation` (1), its state one record by goal object. The location
//! goal is every move order, the group paths' slots, forced moves, facing on arrival and the automatic waypoints.
//!
//! The original's members are the record's fields (`mLocation`, `mYaw`, `mIsForcedMove`, `mShouldFace`,
//! `mIsAutoWaypoint`, `mUseGroupMovement`, `mGroupPathState`). Its callers read and write them through C++ accessors
//! over [`ee_units_location_goal_get`] / [`ee_units_location_goal_set`] (no host call: the record is copied out and
//! back). The bodies: the copy, the out-of-synch dump and checksum, the debug texts, the goal location, the start, the
//! save and load by version, the facing triggers and `FaceYaw` (the transformation's arithmetic over ee_ge, the
//! C++'s `Apply`, `UMArcTan2` and `SetOrientationYPR` forward there). The rest is the base goal's (`GetDestination`
//! told to the group, `Step`, `SetOwner`, `Abandon`, `ReplaceUnit`, `Suits` true, three path attempts).
//!
//! Reentrancy: no lock is held across a host call; `Start` and `FaceYaw` read the record before their host calls
//! and write nothing.

use crate::ids::{GoalId, UnitHandle};
use crate::units::rust_goal::{BodySnapshot, GoalAction, GoalArgs};
use std::f32::consts::{PI, TAU};

use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{GeTransformation, GeVector};
use ee_base::math::um::um_arctan2;

use crate::units::goal_obj::GoalOrder;
use crate::units::rust_goal::{base_condition, EeUnitsGoalIo, GoalHost, TRIGGER_UNIT_FACING_NOT_REQUIRED};
use crate::world::goal::GoalKind;

/// `kGoalLocation`
pub const GOAL_LOCATION: u8 = 1;
/// `kActionPrepareToMove`, `kActionIdle`, `kActionTurnToUnitFacing`
pub const ACTION_PREPARE_TO_MOVE: i64 = 8000;
pub const ACTION_IDLE: i64 = 5000;
pub const ACTION_TURN_TO_UNIT_FACING: i64 = 9006;
/// `kTriggerCompletedUnitFacing`
pub const TRIGGER_COMPLETED_UNIT_FACING: i64 = 9015;
/// `kUnitCategoryAirplane`, `kUnitCategoryPlanetSpaceship`: the start's aircraft
pub const CATEGORY_AIRPLANE: i64 = 3;
pub const CATEGORY_PLANET_SPACESHIP: i64 = 0x22;

/// `kOneDegree` (0x447898)
const ONE_DEGREE: f32 = 0.017_453_292;

/// A location goal's state (`EEUGLocation`'s members).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsLocationGoal {
    /// `mLocation`
    pub location: [f32; 3],
    /// `mYaw`: the heading to face on arrival
    pub yaw: f32,
    /// `mIsForcedMove`, `mShouldFace`, `mIsAutoWaypoint`, `mUseGroupMovement`
    pub forced_move: bool,
    pub should_face: bool,
    pub auto_waypoint: bool,
    pub group_movement: bool,
    /// `mGroupPathState`
    pub group_path_state: u8,
}

/// The goal's record (zeros for none).
#[cfg(test)]
pub fn get(goal: GoalId, sim_world: &crate::World) -> EeUnitsLocationGoal {
    with_argument(goal, sim_world).1
}

/// The goal's record in `world` (zeros for none).
pub fn get_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> EeUnitsLocationGoal {
    GoalOrder::read_in(world.goals(), goal).body.location()
}

fn state(host: &dyn LocationHost, goal: GoalId, sim_world: &crate::World) -> EeUnitsLocationGoal {
    GoalOrder::read_for(host.world_owner(), goal, sim_world).body.location()
}

#[cfg(test)]
pub(super) fn with_argument(goal: GoalId, sim_world: &crate::World) -> (bool, EeUnitsLocationGoal) {
    let order = GoalOrder::read_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world);
    (order.base.is_some_and(|b| b.b1c), order.body.location())
}

pub fn with_argument_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> (bool, EeUnitsLocationGoal) {
    let order = GoalOrder::read_in(world.goals(), goal);
    (order.base.is_some_and(|b| b.b1c), order.body.location())
}

/// The location body is readable directly during construction. Movement,
/// however, also checks the base kind before following an inherited point.
impl BodySnapshot {
    pub(super) fn location(&self) -> EeUnitsLocationGoal {
        match self {
            Self::Location(l) => *l,
            _ => EeUnitsLocationGoal::default(),
        }
    }

    fn movement(&self, kind: u8) -> Option<EeUnitsLocationGoal> {
        use crate::combat::goal_heal::GOAL_HEAL_UNIT;
        match (kind, self) {
            (GOAL_LOCATION, _) => Some(self.location()),
            (GOAL_HEAL_UNIT, Self::Heal(bits)) => {
                Some(EeUnitsLocationGoal { location: bits.map(f32::from_bits), ..Default::default() })
            }
            (GOAL_HEAL_UNIT, _) => Some(EeUnitsLocationGoal::default()),
            _ => None,
        }
    }
}

#[cfg(test)]
pub(super) fn movement(goal: impl Into<Option<GoalId>>, sim_world: &crate::World) -> EeUnitsLocationGoal {
    let order = GoalOrder::read_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world);
    order.base.and_then(|b| order.body.movement(b.kind)).unwrap_or_default()
}

pub(crate) fn movement_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> EeUnitsLocationGoal {
    let order = GoalOrder::read_in(world.goals(), goal);
    order.base.and_then(|b| order.body.movement(b.kind)).unwrap_or_default()
}

pub(super) fn movement_of(record: &crate::world::Goal) -> Option<EeUnitsLocationGoal> {
    BodySnapshot::from_state(&record.state).movement(record.kind)
}

/// Apply an order to its live goal. In particular, a queued formation
/// order must check the kind and edit the location on the same generation.
pub(super) enum PathEdit {
    Formation { behind: bool },
    Movement(bool),
    GroupState(u8),
    Point([f32; 3]),
    MovementPoint([f32; 3]),
    Location(EeUnitsLocationGoal),
}

impl PathEdit {
    pub(super) fn apply_in(self, goals: &mut crate::world::goal::Goals, goal: impl Into<Option<GoalId>>) {
        let goal = goal.into();
        let Some(record) = goals.get_mut(goal) else {
            // Synthetic handles in unit tests keep their kind state outside the arena.
            #[cfg(test)]
            if !matches!(self, Self::Formation { .. } | Self::MovementPoint(_)) {
                let mut l = match goals.kind_state(goal) {
                    Some(GoalKind::Location(l)) => *l,
                    _ => EeUnitsLocationGoal::default(),
                };
                self.update_location(&mut l);
                goals.set_kind_state(goal, GoalKind::Location(l));
            }
            return;
        };
        if let Self::MovementPoint(point) = self {
            match record.kind {
                crate::combat::goal_heal::GOAL_HEAL_UNIT => {
                    let location = point.map(f32::to_bits);
                    if let GoalKind::Heal(h) = &mut record.state {
                        h.location = location;
                    } else {
                        record.state = GoalKind::Heal(crate::combat::goal_heal::EeCombatHealGoal {
                            location,
                            ..Default::default()
                        });
                    }
                    return;
                }
                GOAL_LOCATION => {}
                _ => return,
            }
        }
        if let Self::Formation { behind } = self {
            if !behind {
                record.b1d = true;
                return;
            }
            if record.kind != GOAL_LOCATION {
                return;
            }
        }
        if let GoalKind::Location(l) = &mut record.state {
            self.update_location(l);
        } else {
            let mut l = EeUnitsLocationGoal::default();
            self.update_location(&mut l);
            record.state = GoalKind::Location(l);
        }
    }
    fn update_location(self, record: &mut EeUnitsLocationGoal) {
        match self {
            Self::Formation { .. } => record.group_path_state = 0,
            Self::GroupState(state) => record.group_path_state = state,
            Self::Movement(group) => record.group_movement = group,
            Self::Point(point) | Self::MovementPoint(point) => record.location = point,
            Self::Location(location) => *record = location,
        }
    }
}

#[cfg(test)]
pub(crate) fn put(goal: GoalId, x: EeUnitsLocationGoal, sim_world: &mut crate::World) {
    crate::units::rust_goal::GoalUpdate::Path(PathEdit::Location(x)).apply(goal, sim_world);
}

fn put_for(host: &dyn LocationHost, goal: GoalId, x: EeUnitsLocationGoal, sim_world: &mut crate::World) {
    crate::units::rust_goal::GoalUpdate::Path(PathEdit::Location(x)).apply_for(host.world_owner(), goal, sim_world);
}

fn remove_for(host: &dyn LocationHost, goal: GoalId, sim_world: &mut crate::World) {
    crate::units::goal_obj::detach_for(host.world_owner(), goal, sim_world);
}

/// The location goal's host calls beyond the common ones.
pub trait LocationHost: GoalHost {
    /// Resolve the move and update the search timer before notifying the class.
    fn start_location(&mut self, unit: UnitHandle, destination: EeUnitsLocationGoal, sim_world: &mut crate::World);
    /// the unit's `mPhysicalModel.GetLocation()`
    fn unit_transformation(&mut self, unit: UnitHandle, sim_world: &crate::World) -> GeTransformation;
    /// the unit's `SetTransformation(t, true)`
    fn set_transformation(&mut self, unit: UnitHandle, t: &GeTransformation, sim_world: &mut crate::World);
    /// `mGoalQueues[0].mGoals.size()`
    fn goal_queue_len(&mut self, unit: UnitHandle, sim_world: &crate::World) -> i64;
    /// the file's `float` calls
    fn write_f32(&mut self, value: f32) -> i32;
    fn read_f32(&mut self, value: &mut f32) -> i32;
}

/// The four constructors: the location, the forced-move, facing (with its yaw), auto-waypoint flags and the group path
/// state; no group movement (the `(bool, ...)` load constructor: 0, 0, 0, yaw 0, no facing).
fn create_for(host: &dyn LocationHost, goal: GoalId, x: EeUnitsLocationGoal, sim_world: &mut crate::World) {
    put_for(host, goal, EeUnitsLocationGoal { group_movement: false, ..x }, sim_world);
}

/// `Clone`: a new goal with the location, the settings and the group movement flag (`b1c` the base goal's flag).
pub fn clone_goal(goal: GoalId, b1c: bool, host: &mut dyn LocationHost, sim_world: &mut crate::World) -> GoalId {
    let x = state(host, goal, sim_world);
    let copy = host.new_goal(GOAL_LOCATION, b1c, sim_world);
    put_for(host, copy, x, sim_world);
    copy
}

/// `DumpOutOfSynch`: the location, yaw, flags and group path state (the base goal's dump is empty).
pub fn dump(goal: GoalId, host: &mut dyn LocationHost, sim_world: &crate::World) {
    let x = state(host, goal, sim_world);
    let p = "OUT OF SYNCH DUMP:  EEUGLocation - ";
    let [lx, ly, lz] = x.location.map(f64::from);
    host.append(&format!("{p}Location is ({lx:6.6}, {ly:6.6}, {lz:6.6})\n"));
    host.append(&format!("{p}Yaw is {:6.6}\n", f64::from(x.yaw)));
    host.append(&format!("{p}Forced Move Flag is {}\n", i32::from(x.forced_move)));
    host.append(&format!("{p}Should Face Flag is {}\n", i32::from(x.should_face)));
    host.append(&format!("{p}Is Auto Waypoint Flag is {}\n", i32::from(x.auto_waypoint)));
    host.append(&format!("{p}Use Group Movement Flag is {}\n", i32::from(x.group_movement)));
    host.append(&format!("{p}Group Path State is {}\n", x.group_path_state));
}

/// `GetOutOfSynchChecksum`'s own part: the raw bits of the location and yaw, the flags and the group path state.
pub(super) fn checksum_of(x: EeUnitsLocationGoal) -> i64 {
    let bits = |v: f32| v.to_bits() as i32;
    let mut sum = bits(x.location[0]);
    sum = sum.wrapping_add(bits(x.location[1]));
    sum = sum.wrapping_add(bits(x.location[2]));
    let rest = bits(x.yaw)
        .wrapping_add(i32::from(x.forced_move))
        .wrapping_add(i32::from(x.should_face))
        .wrapping_add(i32::from(x.auto_waypoint))
        .wrapping_add(i32::from(x.group_movement))
        .wrapping_add(i32::from(x.group_path_state));
    i64::from(sum.wrapping_add(rest))
}

/// `GetDebugLine`: "loc", the location and the auto-waypoint flag.
pub fn debug_line(goal: GoalId, host: &mut dyn LocationHost, sim_world: &crate::World) {
    let x = state(host, goal, sim_world);
    let [lx, ly, lz] = x.location.map(f64::from);
    host.append(&format!("loc {lx:.2},{ly:.2},{lz:.2}: auto({})", i32::from(x.auto_waypoint)));
}

/// `GetDebugText`: the location, auto-waypoint flag, yaw, attack move (not forced) and facing flag.
pub fn debug_text(goal: GoalId, host: &mut dyn LocationHost, sim_world: &crate::World) {
    let x = state(host, goal, sim_world);
    let [lx, ly, lz] = x.location.map(f64::from);
    let tf = |b: bool| if b { "true" } else { "false" };
    host.append(&format!(
        "Location: {lx:.2},{ly:.2},{lz:.2}\nAutoWaypoint:{}\nYaw:{:.4}\nAttackMove:{}\nShouldFace:{}\n",
        tf(x.auto_waypoint),
        f64::from(x.yaw),
        tf(!x.forced_move),
        tf(x.should_face)
    ));
}

/// `FaceYaw`: whether the unit already faces the goal's yaw (within one degree); if so, it is turned to that yaw
/// exactly (its transformation's orientation set, the position kept, its tiles updated).
pub fn face_yaw(goal: GoalId, unit: UnitHandle, host: &mut dyn LocationHost, sim_world: &mut crate::World) -> bool {
    let yaw = state(host, goal, sim_world).yaw;
    face_yaw_at(yaw, unit, host, sim_world)
}

fn face_yaw_at(yaw: f32, unit: UnitHandle, host: &mut dyn LocationHost, sim_world: &mut crate::World) -> bool {
    let t = host.unit_transformation(unit, sim_world);
    face_yaw_with(yaw, t, |turned| host.set_transformation(unit, turned, sim_world))
}

/// `FaceYaw`'s test and turn over a unit's transformation `t`: whether it faces `yaw` within one degree; if so `set`
/// gets it turned to that yaw exactly (the combat heal goal's location fallback, combat/cg_goal.rs, at yaw 0).
pub(crate) fn face_yaw_with(yaw: f32, t: GeTransformation, set: impl FnOnce(&GeTransformation)) -> bool {
    let d = t.apply_vector(GeVector { x: 0.0, y: 1.0, z: 0.0 });
    let heading = um_arctan2(-d.x, d.y);
    let mut delta = heading - yaw;
    // the original's -3.1415927f, 6.2831855f: f32's pi and tau
    if delta < -PI {
        delta += TAU;
    } else if delta > PI {
        delta -= TAU;
    }
    let faces = (-ONE_DEGREE..=ONE_DEGREE).contains(&delta);
    if faces {
        let mut turned = t;
        turned.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
        set(&turned);
    }
    faces
}

/// `Start`: a unit that is no aircraft and stands on the location turns to face (or idles); otherwise it prepares to
/// move, an unforced move resetting its target search timer first. Each start also tells the class (`ActionChanged`).
pub fn start(goal: GoalId, unit: UnitHandle, host: &mut dyn LocationHost, sim_world: &mut crate::World) {
    let destination = state(host, goal, sim_world);
    host.start_location(unit, destination, sim_world);
}

fn airborne(category: i64) -> bool {
    matches!(category, CATEGORY_AIRPLANE | CATEGORY_PLANET_SPACESHIP)
}

impl EeUnitsLocationGoal {
    /// The answers that need only the goal. Facing turns the unit, and the queue may excuse it.
    pub(super) fn known_answer(&self, event: i64) -> Option<bool> {
        match event {
            TRIGGER_COMPLETED_UNIT_FACING => None,
            TRIGGER_UNIT_FACING_NOT_REQUIRED => (!self.should_face).then_some(true),
            _ => Some(base_condition(event)),
        }
    }

    /// Aircraft skip the position test and keep their target timer.
    fn movement(self, position: Option<[f32; 3]>) -> (i64, bool) {
        match position {
            None => (ACTION_PREPARE_TO_MOVE, false),
            Some(p) if p == self.location => {
                (if self.should_face { ACTION_TURN_TO_UNIT_FACING } else { ACTION_IDLE }, false)
            }
            Some(_) => (ACTION_PREPARE_TO_MOVE, !self.forced_move),
        }
    }

    pub(super) fn prepare_start(self, world: &mut crate::World, unit: UnitHandle) -> i64 {
        let view = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle");
        let category = view.class_in(world).map_or(0, |c| c.category() as i64);
        let position = (!airborne(category)).then(|| {
            let t = GeTransformation { m: view.transform_in(world) };
            [t.x(), t.y(), t.z()]
        });
        let (action, reset) = self.movement(position);
        if reset {
            world.units_mut().get_by_handle_mut(unit).expect("a unit handle").complex.mTargetSearchTimer = 0;
        }
        action
    }
}

/// `EvaluateCondition`: facing done (`FaceYaw`), facing not required (no facing, or more goals queued after this
/// one); any other event the base goal's.
pub fn evaluate(
    goal: GoalId,
    unit: UnitHandle,
    event: i64,
    host: &mut dyn LocationHost,
    sim_world: &mut crate::World,
) -> bool {
    evaluate_at(state(host, goal, sim_world), unit, event, host, sim_world)
}

fn evaluate_at(
    x: EeUnitsLocationGoal,
    unit: UnitHandle,
    event: i64,
    host: &mut dyn LocationHost,
    sim_world: &mut crate::World,
) -> bool {
    match event {
        TRIGGER_COMPLETED_UNIT_FACING => face_yaw_at(x.yaw, unit, host, sim_world),
        TRIGGER_UNIT_FACING_NOT_REQUIRED => !x.should_face || host.goal_queue_len(unit, sim_world) > 1,
        _ => base_condition(event),
    }
}

/// Only operations that consume the location before their first host call.
/// In particular, save and load must see changes made by the base codec.
pub(super) enum LocationRead {
    Location,
    Destination,
    Start,
    Evaluate,
    FaceYaw,
}

impl LocationRead {
    pub(super) fn for_action(action: GoalAction) -> Option<Self> {
        Some(match action {
            GoalAction::Location => Self::Location,
            GoalAction::Destination => Self::Destination,
            GoalAction::Start => Self::Start,
            GoalAction::Evaluate => Self::Evaluate,
            GoalAction::FaceYaw => Self::FaceYaw,
            _ => return None,
        })
    }

    pub(super) fn run(
        self,
        x: EeUnitsLocationGoal,
        args: GoalArgs,
        io: &mut EeUnitsGoalIo,
        host: &mut dyn LocationHost,
        sim_world: &mut crate::World,
    ) -> i64 {
        match (self, args.unit()) {
            (Self::Location, _) => io.f[..3].copy_from_slice(&x.location),
            (Self::Destination, unit) => {
                io.f[..3].copy_from_slice(&x.location);
                if let Some(unit) = unit {
                    super::rust_goal::Destination::GroupOnly.reserve(host, unit, x.location, sim_world);
                }
            }
            (Self::Start, Some(unit)) => host.start_location(unit, x, sim_world),
            (Self::Evaluate, Some(unit)) => {
                return i64::from(evaluate_at(x, unit, args.event(), host, sim_world));
            }
            (Self::FaceYaw, Some(unit)) => return i64::from(face_yaw_at(x.yaw, unit, host, sim_world)),
            (Self::Start | Self::Evaluate | Self::FaceYaw, None) => {}
        }
        0
    }
}

fn save_point(p: [f32; 3], host: &mut dyn LocationHost) -> i32 {
    if !host.file_open() {
        return 4;
    }
    for v in p {
        let result = host.write_f32(v);
        if result != 0 {
            return result;
        }
    }
    0
}

fn load_point(p: &mut [f32; 3], host: &mut dyn LocationHost) -> i32 {
    if !host.file_open() {
        return 4;
    }
    for v in p.iter_mut() {
        let result = host.read_f32(v);
        if result != 0 {
            return result;
        }
    }
    0
}

/// The first save version holding the group path state (the original never saved it: a load had 0, so a goal
/// waiting for its group path (1) asked an ordinary one, and the out-of-synch checksum differed).
pub(crate) const GROUP_PATH_STATE_MINOR: u32 = 282;

/// `Save`'s part after the base goal's: the location, forced-move flag, yaw, facing, auto-waypoint and group
/// movement flags, then (new, 0.282) the group path state as a u32; the first failing status.
pub fn save(goal: GoalId, host: &mut dyn LocationHost, sim_world: &crate::World) -> i32 {
    let x = state(host, goal, sim_world);
    let mut r = save_point(x.location, host);
    if r == 0 {
        r = host.write_bool(x.forced_move);
    }
    if r == 0 {
        r = host.write_f32(x.yaw);
    }
    if r == 0 {
        r = host.write_bool(x.should_face);
    }
    if r == 0 {
        r = host.write_bool(x.auto_waypoint);
    }
    if r == 0 {
        r = host.write_bool(x.group_movement);
    }
    if r == 0 {
        r = host.write_u32(u32::from(x.group_path_state));
    }
    r
}

/// `Load`'s part after the base goal's: the location and the settings the save's version has (forced move from
/// 0.15, yaw and facing from 0.26, auto waypoint from 0.135, group movement from 0.173, the group path state from
/// 0.282); a field not read keeps its value; the first failing status.
pub fn load(goal: GoalId, major: u32, minor: u32, host: &mut dyn LocationHost, sim_world: &mut crate::World) -> i32 {
    load_state(state(host, goal, sim_world), goal, (major, minor), host, sim_world)
}

pub(super) fn load_state(
    mut x: EeUnitsLocationGoal,
    goal: GoalId,
    (major, minor): (u32, u32),
    host: &mut dyn LocationHost,
    sim_world: &mut crate::World,
) -> i32 {
    let old = major == 0;
    // the fields each version has, in the file's order
    let forced = !(old && minor <= 14);
    let facing = !(old && minor <= 25);
    let auto = !(old && minor < 135);
    let group = !(old && minor < 173);
    let mut r = load_point(&mut x.location, host);
    if forced && r == 0 {
        r = host.read_bool(&mut x.forced_move);
    }
    if facing && r == 0 {
        r = host.read_f32(&mut x.yaw);
    }
    if facing && r == 0 {
        r = host.read_bool(&mut x.should_face);
    }
    if auto && r == 0 {
        r = host.read_bool(&mut x.auto_waypoint);
    }
    if group && r == 0 {
        r = host.read_bool(&mut x.group_movement);
    }
    if !(old && minor < GROUP_PATH_STATE_MINOR) && r == 0 {
        let mut state = u32::from(x.group_path_state);
        r = host.read_u32(&mut state);
        x.group_path_state = state as u8;
    }
    put_for(host, goal, x, sim_world);
    r
}

/// The location goal's bodies (`ee_units_rust_goal`'s dispatch for `kGoalLocation`).
pub fn body(
    op: GoalAction,
    goal: GoalId,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    host: &mut dyn LocationHost,
    sim_world: &mut crate::World,
) -> i64 {
    if let Some(read) = LocationRead::for_action(op) {
        return read.run(state(host, goal, sim_world), args, io, host, sim_world);
    }
    let (major, minor) = args.version();
    match (op, args.unit()) {
        (GoalAction::NewLocation, _) => create_for(
            host,
            goal,
            EeUnitsLocationGoal {
                location: [io.f[0], io.f[1], io.f[2]],
                yaw: io.f[3],
                forced_move: io.i[0] != 0,
                should_face: io.i[1] != 0,
                auto_waypoint: io.i[2] != 0,
                group_movement: false,
                group_path_state: io.i[3] as u8,
            },
            sim_world,
        ),
        (GoalAction::Destroy, _) => remove_for(host, goal, sim_world),
        (GoalAction::Clone, _) => io.goal = Some(clone_goal(goal, args.copy(), host, sim_world)),
        (GoalAction::Checksum, _) => return checksum_of(state(host, goal, sim_world)),
        (GoalAction::Dump, _) => dump(goal, host, sim_world),
        (GoalAction::DebugLine, _) => debug_line(goal, host, sim_world),
        (GoalAction::DebugText, _) => debug_text(goal, host, sim_world),
        (GoalAction::StartAction, _) => return ACTION_PREPARE_TO_MOVE,
        (GoalAction::Save, _) => return i64::from(save(goal, host, sim_world)),
        (GoalAction::Load, _) => return i64::from(load(goal, major, minor, host, sim_world)),
        // the base goal's: RepairPointers 0 (no pointers), Step, SetOwner, Abandon, AddCreatedUnit, Work,
        // PathTaken, ReplaceUnit do nothing (Suits and the path attempts are the dispatch's defaults)
        _ => {}
    }
    0
}

// ---- the C ABI: the accessors' record (no host call)

/// The goal's record into `out` (zeros for a goal that has none).
#[cfg(test)]
pub fn ee_units_location_goal_get(goal: GoalId, out: &mut EeUnitsLocationGoal, sim_world: &crate::World) {
    *out = get(goal, sim_world);
}

#[cfg(test)]
#[path = "location_tests.rs"]
mod tests;
