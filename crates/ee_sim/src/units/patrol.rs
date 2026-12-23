//! Patrol routes and goals share a world. Each live patrol retains its
//! route and its current point. Save records hold IDs until repair.
use super::patrol_group::Release;
use crate::ids::{GoalId, PatrolGroupId, UnitHandle};
use crate::units::goal_obj::{detach_for, GoalMutation, GoalOrder, GoalSeed};
use crate::units::rust_goal::GoalUpdate;
use crate::units::rust_goal::{hex8, EeUnitsGoalIo, GoalHost, Held};
use crate::units::rust_goal::{GoalAction, GoalArgs};
use crate::world::goal::GoalKind;
use std::ops::ControlFlow;

/// `kActionGetNextPatrolPoint`, `kActionPrepareToMove`
const ACTION_GET_NEXT_PATROL_POINT: i64 = 8020;
const ACTION_PREPARE_TO_MOVE: i64 = 8000;

/// One patrol goal's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patrol {
    group: Held<PatrolGroupId>,
    target: Held,
    forward: bool,
}

impl Patrol {
    fn read_in(world: &crate::World, goal: GoalId) -> Self {
        match world.goals().kind_state(goal) {
            Some(GoalKind::Patrol(p)) => *p,
            _ => Patrol { group: Held::None, target: Held::None, forward: true },
        }
    }

    /// Saved IDs awaiting legacy pointer repair must not become missing
    /// targets in a portable checkpoint.
    pub(super) fn live_handles(self) -> Option<(PatrolGroupId, Option<UnitHandle>, bool)> {
        let Held::Object(route) = self.group else { return None };
        let point = match self.target {
            Held::None => None,
            Held::Object(unit) => Some(unit),
            Held::Saved(_) => return None,
        };
        Some((route, point, self.forward))
    }

    pub(super) fn from_checkpoint(
        world: &mut crate::World,
        route: crate::ids::PatrolGroupId,
        target: Option<crate::ids::UnitId>,
        forward: bool,
        retain: bool,
    ) -> Self {
        let point = target.map(|id| world.units().key_of(id).expect("installed patrol point"));
        let patrol = Self { group: Held::Object(route), target: Held::of(point), forward };
        if retain {
            patrol.retain_in(world, true);
        }
        patrol
    }

    fn retain_in(self, world: &mut crate::World, retain_point: bool) {
        if let Held::Object(group) = self.group {
            world.patrol_groups_mut().get_mut(group).expect("live patrol group handle").retain();
        }
        if retain_point {
            if let Some(id) = self.target.object().and_then(|point| world.units().id_of_handle(point)) {
                world.units_mut().add_holder(id);
            }
        }
    }

    pub(super) fn target_handle(&self) -> Option<UnitHandle> {
        self.target.object()
    }

    pub(super) fn empty(group: PatrolGroupId) -> Self {
        Self { group: Held::Object(group), target: Held::None, forward: true }
    }
}

fn state_for(owner: &dyn crate::world::game_hooks::GameWorld, goal: GoalId, sim_world: &crate::World) -> Patrol {
    use crate::units::rust_goal::BodySnapshot;
    match GoalOrder::read_for(owner, goal, sim_world).body {
        BodySnapshot::Patrol(state) => state,
        _ => Patrol { group: Held::None, target: Held::None, forward: true },
    }
}

fn state<H: PatrolHost + ?Sized>(host: &H, goal: GoalId, sim_world: &crate::World) -> Patrol {
    state_for(host.world_owner(), goal, sim_world)
}

fn put<H: PatrolHost + ?Sized>(host: &H, goal: GoalId, state: Patrol, sim_world: &mut crate::World) {
    GoalUpdate::Patrol(state).apply_for(host.world_owner(), goal, sim_world);
}

pub(super) fn order_point(world: &crate::World, goal: impl Into<Option<GoalId>>) -> Option<UnitHandle> {
    let Some(GoalKind::Patrol(p)) = world.goals().kind_state(goal) else { return None };
    p.target.object().or_else(|| {
        let route = world.patrol_groups().get(p.group.object()?)?;
        route.points().last().copied()
    })
}

/// Select the fields needed by each synchronous goal operation. The debug
/// text is the only operation that needs the list of point tiles.
pub enum RouteInfo {
    Identity,
    SavedId,
    Count,
    Tiles,
}

#[derive(Default)]
pub struct RouteDetails {
    id: u32,
    count: u32,
    tiles: Vec<(i64, i64)>,
}

impl RouteInfo {
    pub(super) fn read(self, record: super::goal_obj::GoalRecord<'_>) -> (Patrol, RouteDetails) {
        let world = record.world;
        let p = match record.kind {
            Some(GoalKind::Patrol(p)) => *p,
            _ => Patrol { group: Held::None, target: Held::None, forward: true },
        };
        let mut summary = RouteDetails::default();
        if let Some(route) = p.group.object().and_then(|group| world.patrol_groups().get(group)) {
            summary.id = route.id();
            summary.count = route.points().len() as u32;
            if matches!(self, Self::Tiles) {
                summary.tiles = route
                    .points()
                    .iter()
                    .map(|&u| crate::world::UnitView::from_world_handle(world, u).expect("a patrol point").tile_xy())
                    .collect();
            }
        }
        (p, summary)
    }
}

pub trait PatrolHost: GoalHost {
    fn release_route(&mut self, group: PatrolGroupId, sim_world: &mut crate::World);
    fn install_route(&mut self, goal: GoalId, change: RouteChange, sim_world: &mut crate::World) -> Patrol {
        let mut pass = RoutePass::Begin { goal, change };
        loop {
            match pass.commit_for(self.world_owner(), sim_world) {
                ControlFlow::Break(patrol) => return patrol,
                ControlFlow::Continue((resume, points)) => {
                    #[cfg(not(test))]
                    super::patrol_group::detach_route_points(self.world_owner(), points, sim_world);
                    #[cfg(test)]
                    let _ = points;
                    pass = resume;
                }
            }
        }
    }
    fn details(&mut self, goal: GoalId, info: RouteInfo, sim_world: &crate::World) -> (Patrol, RouteDetails);
    fn choose_point(
        &mut self,
        goal: GoalId,
        unit: UnitHandle,
        movement: PatrolMove,
        sim_world: &mut crate::World,
    ) -> bool {
        let mut change = PointChange::Begin { goal, unit, movement };
        loop {
            match change.commit_for(self.world_owner(), sim_world) {
                ControlFlow::Break(selected) => return selected,
                ControlFlow::Continue((release, selection)) => {
                    #[cfg(not(test))]
                    release.finish(self.world_owner(), sim_world);
                    #[cfg(test)]
                    let _ = release;
                    change = PointChange::Resume(selection);
                }
            }
        }
    }
    fn attach_empty(&mut self, goal: GoalId, sim_world: &mut crate::World) {
        NewPatrol(goal).commit_for(self.world_owner(), sim_world);
    }
    fn copy_route(&mut self, patrol: Patrol, arg: bool, sim_world: &mut crate::World) -> GoalId {
        GoalSeed::CopyPatrol(patrol).allocate_for(self.world_owner(), arg, sim_world).expect("a patrol clone")
    }
    fn repair_route(&mut self, goal: GoalId, sim_world: &mut crate::World) -> i32 {
        super::goal_obj::GoalLinks::SavedPatrol.run(self.world_owner(), goal, sim_world)
    }
}

pub enum PatrolMove {
    Start,
    Step,
}

/// Retained points need no callbacks. Only a final release splits the change
/// into two borrows. Keep a step's destination across teardown, but resolve
/// the nearest point for a fresh start after teardown has finished.
enum PointChange {
    Begin { goal: GoalId, unit: UnitHandle, movement: PatrolMove },
    Resume(SelectPoint),
}

impl GoalMutation for PointChange {
    type Pending = ControlFlow<bool, (super::cu_records::FinalRelease, SelectPoint)>;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let (goal, unit, movement) = match self {
            Self::Begin { goal, unit, movement } => (goal, unit, movement),
            Self::Resume(selection) => return ControlFlow::Break(selection.prepare_in(world)),
        };
        let (patrol, point) = match movement {
            PatrolMove::Start => {
                let patrol = Patrol::read_in(world, goal);
                (patrol, PatrolPoint::Nearest { unit })
            }
            PatrolMove::Step => {
                let Some((p, next)) = (Advance { goal, unit }).prepare_in(world) else {
                    return ControlFlow::Break(false);
                };
                (p, PatrolPoint::Next(next))
            }
        };
        let selection = SelectPoint { goal, patrol, point };
        if let Held::Object(old) = patrol.target {
            if let Some(release) = super::cu_records::FinalRelease::take(world, Some(old)) {
                return ControlFlow::Continue((release, selection));
            }
        }
        ControlFlow::Break(selection.prepare_in(world))
    }
}

/// Publish the new direction before the previous point's release can reenter.
/// A missing neighbor still changes the direction at the end of a route.
struct Advance {
    goal: GoalId,
    unit: UnitHandle,
}
impl Advance {
    fn prepare_in(self, world: &mut crate::World) -> Option<(Patrol, UnitHandle)> {
        let actor = crate::world::UnitView::from_world_handle(world, self.unit).expect("a unit handle");
        let (p, next) = advance_in(world, self.goal, &actor)?;
        if next.is_none() || p.target.object().is_some() {
            world.goals_mut().set_kind_state(self.goal, GoalKind::Patrol(p));
        }
        next.map(|next| (p, next))
    }
}

#[derive(Clone, Copy)]
enum PatrolPoint {
    Nearest { unit: UnitHandle },
    Next(UnitHandle),
}

struct SelectPoint {
    goal: GoalId,
    patrol: Patrol,
    point: PatrolPoint,
}
impl SelectPoint {
    fn prepare_in(self, world: &mut crate::World) -> bool {
        let Self { goal, mut patrol, point } = self;
        let next = match point {
            PatrolPoint::Nearest { unit } => {
                patrol.target = Held::None;
                world.goals_mut().set_kind_state(goal, GoalKind::Patrol(patrol));
                let (x, y) = crate::world::UnitView::from_world_handle(world, unit).expect("a unit handle").tile_xy();
                let route = patrol.group.object().and_then(|group| world.patrol_groups().get(group));
                route.and_then(|route| route.closest(world.units(), [x as i32, y as i32]))
            }
            PatrolPoint::Next(point) => Some(point),
        };
        let Some(next) = next else { return false };
        patrol.target = Held::Object(next);
        world.goals_mut().set_kind_state(goal, GoalKind::Patrol(patrol));
        super::step::UnitStep::for_tick(world, next).retain();
        if matches!(point, PatrolPoint::Next(_)) {
            super::goal_obj::update_attempts(world.goals_mut(), goal, 0, None, true);
        }
        true
    }
}

pub enum RouteChange {
    Create(Patrol),
    Replace(Held<PatrolGroupId>),
}

/// A final release with points must leave the previous route visible
/// during their callbacks. The saved point and direction survive reentry.
enum RoutePass {
    Begin { goal: GoalId, change: RouteChange },
    Finish { release: Release, install: InstallRoute },
}

impl GoalMutation for RoutePass {
    type Pending = ControlFlow<Patrol, (Self, Vec<UnitHandle>)>;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let install = match self {
            Self::Begin { goal, change: RouteChange::Create(patrol) } => {
                InstallRoute { goal, patrol, retain_point: true }
            }
            Self::Begin { goal, change: RouteChange::Replace(group) } => {
                let mut patrol = Patrol::read_in(world, goal);
                let old = patrol.group;
                patrol.group = group;
                let install = InstallRoute { goal, patrol, retain_point: false };
                if let Held::Object(group) = old {
                    if let ControlFlow::Continue((release, points)) = Release::Group(group).prepare_in(world) {
                        return ControlFlow::Continue((Self::Finish { release, install }, points));
                    }
                }
                install
            }
            Self::Finish { release, install } => {
                let retired = release.prepare_in(world);
                debug_assert!(matches!(retired, ControlFlow::Break(true)));
                install
            }
        };
        let patrol = install.patrol;
        install.prepare_in(world);
        ControlFlow::Break(patrol)
    }
}

/// A newly installed route retains its group before its point. Changing
/// just the group keeps the existing point reference. The old route may
/// run teardown callbacks, so callers must release it before starting.
struct InstallRoute {
    goal: GoalId,
    patrol: Patrol,
    retain_point: bool,
}

impl InstallRoute {
    fn prepare_in(self, world: &mut crate::World) {
        self.patrol.retain_in(world, self.retain_point);
        world.goals_mut().set_kind_state(self.goal, GoalKind::Patrol(self.patrol));
    }
}

/// Reference acquisition cannot run a callback. Allocate and initialize
/// the patrol before returning the newly created goal to the caller.
pub(super) fn install_in(
    world: &mut crate::World,
    goal: GoalId,
    group: Option<PatrolGroupId>,
    target: Option<UnitHandle>,
) {
    let patrol = Patrol { group: Held::of(group), target: Held::of(target), forward: true };
    InstallRoute { goal, patrol, retain_point: true }.prepare_in(world);
}

struct NewPatrol(GoalId);

impl GoalMutation for NewPatrol {
    type Pending = ();
    fn prepare_in(self, world: &mut crate::World) {
        let state = super::goal_calls::empty_goal(world, super::rust_goal::GOAL_PATROL);
        let _ = world.goals_mut().replace_kind_state(self.0, state);
    }
}

/// `EEUGPatrol(inArg)`: the route and the goal's first reference are
/// installed together, just as for direct creation through GoalSeed.
pub fn create_empty(goal: GoalId, host: &mut dyn PatrolHost, sim_world: &mut crate::World) {
    host.attach_empty(goal, sim_world);
}

/// `EEUGPatrol(inGroup, inTarget, inArg)`: both referenced, forward.
pub fn create(
    goal: GoalId,
    group: Option<PatrolGroupId>,
    target: Option<UnitHandle>,
    host: &mut dyn PatrolHost,
    sim_world: &mut crate::World,
) {
    let patrol = Patrol { group: Held::of(group), target: Held::of(target), forward: true };
    host.install_route(goal, RouteChange::Create(patrol), sim_world);
}

/// The destructor: the group and the point released.
pub fn destroy(goal: GoalId, host: &mut dyn PatrolHost, sim_world: &mut crate::World) {
    let Some(GoalKind::Patrol(p)) = detach_for(host.world_owner(), goal, sim_world) else { return };
    release(p, host, sim_world);
}

pub(super) fn release(p: Patrol, host: &mut dyn PatrolHost, sim_world: &mut crate::World) {
    if let Held::Object(g) = p.group {
        host.release_route(g, sim_world);
    }
    if let Held::Object(t) = p.target {
        host.dereference(t, sim_world);
    }
}

/// The current point (`mTarget`; 0: none or not resolved), the group (`mPatrolGroup`), the direction.
#[cfg(test)]
pub fn target(goal: GoalId, sim_world: &crate::World) -> Option<UnitHandle> {
    state_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world).target_handle()
}

impl Patrol {
    pub(super) fn group_handle(&self) -> Option<PatrolGroupId> {
        self.group.object()
    }
}

#[cfg(test)]
fn group(goal: GoalId, sim_world: &crate::World) -> Option<PatrolGroupId> {
    state_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world).group_handle()
}

pub fn group_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> Option<PatrolGroupId> {
    match GoalOrder::read_in(world.goals(), goal).body {
        crate::units::rust_goal::BodySnapshot::Patrol(p) => p.group_handle(),
        _ => None,
    }
}

#[cfg(test)]
pub fn forward(goal: GoalId, sim_world: &crate::World) -> bool {
    state_for(crate::units::rust_goal::TEST_GOAL_OWNER, goal, sim_world).forward
}

/// `SetPatrolGroup(inGroup)`: the old group released, the new one referenced.
pub fn set_group(goal: GoalId, group: Option<PatrolGroupId>, host: &mut dyn PatrolHost, sim_world: &mut crate::World) {
    host.install_route(goal, RouteChange::Replace(Held::of(group)), sim_world);
}

/// `GetOutOfSynchChecksum`'s part: the group's id, the point's unit id, the direction (the original reads the
/// group's id unguarded; a goal always has one when checked).
pub fn checksum(goal: GoalId, host: &mut dyn PatrolHost, sim_world: &crate::World) -> i64 {
    let (p, details) = host.details(goal, RouteInfo::Identity, sim_world);
    let target = match p.target {
        Held::Object(t) => i64::from(host.unit_id(t, sim_world) as i32),
        _ => 0,
    };
    patrol_sum(details.id, target, p.forward)
}

fn patrol_sum(route: u32, target: i64, forward: bool) -> i64 {
    i64::from(route as i32).wrapping_add(target).wrapping_add(i64::from(forward))
}

pub(super) fn checksum_in(record: super::goal_obj::GoalRecord<'_>) -> i64 {
    let (p, details) = RouteInfo::Identity.read(record);
    let target = match p.target {
        Held::Object(t) => {
            i64::from(crate::world::UnitView::from_world_handle(record.world, t).expect("a unit handle").id() as i32)
        }
        _ => 0,
    };
    patrol_sum(details.id, target, p.forward)
}

impl Patrol {
    fn advance(mut self, mut neighbor: impl FnMut(bool) -> Option<UnitHandle>) -> (Self, Option<UnitHandle>) {
        let mut next = neighbor(self.forward);
        if next.is_none() {
            self.forward = !self.forward;
            next = neighbor(self.forward);
        }
        (self, next)
    }
}

/// Resolve command, movement, turnaround and the single-point stop before
/// any reference callback can change the route.
pub(super) fn advance_in(
    world: &crate::World,
    goal: impl Into<Option<GoalId>>,
    unit: &crate::world::UnitView<'_>,
) -> Option<(Patrol, Option<UnitHandle>)> {
    if i64::from(unit.command_type()) != ACTION_GET_NEXT_PATROL_POINT {
        return None;
    }
    let GoalKind::Patrol(p) = world.goals().kind_state(goal)? else { return None };
    let Held::Object(group) = p.group else { return None };
    let current = p.target.object();
    let route = world.patrol_groups().get(group);
    if route.is_some_and(|r| r.points().len() == 1)
        && current
            .and_then(|current| crate::world::UnitView::from_world_handle(world, current))
            .is_some_and(|point| point.tile_xy() == unit.tile_xy())
    {
        return None;
    }
    Some(p.advance(|forward| {
        route?.adjacent_to(world.units(), current, forward)
    }))
}

/// `Step`: turn back at either end and stay on a one-point patrol already reached.
pub fn step(goal: GoalId, unit: UnitHandle, host: &mut dyn PatrolHost, sim_world: &mut crate::World) {
    if host.choose_point(goal, unit, PatrolMove::Step, sim_world) {
        host.start_action(unit, ACTION_PREPARE_TO_MOVE, sim_world);
    }
}

/// `Start`: the point nearest the unit, the unit moves (nothing without one).
pub fn start(goal: GoalId, unit: UnitHandle, host: &mut dyn PatrolHost, sim_world: &mut crate::World) {
    if host.choose_point(goal, unit, PatrolMove::Start, sim_world) {
        host.start_action(unit, ACTION_PREPARE_TO_MOVE, sim_world);
    }
}

/// `Save`'s part after the base goal's: the group's id (-1: none or empty), the point's unit id (-1: none or
/// invalid), the direction; the first failing status.
pub fn save(goal: GoalId, host: &mut dyn PatrolHost, sim_world: &crate::World) -> i32 {
    let (p, details) = host.details(goal, RouteInfo::SavedId, sim_world);
    let group = if details.count == 0 { u32::MAX } else { details.id };
    let result = host.write_u32(group);
    if result != 0 {
        return result;
    }
    let unit = match p.target {
        Held::Object(t) if host.unit_valid(t, sim_world) => host.unit_id(t, sim_world),
        _ => u32::MAX,
    };
    let result = host.write_u32(unit);
    if result != 0 {
        return result;
    }
    host.write_bool(p.forward)
}

/// `Load`'s part after the base goal's: the group's id (the goal's own group released first), the point's id, the
/// direction; the first failing status. The ids wait for `repair`.
pub fn load(goal: GoalId, host: &mut dyn PatrolHost, sim_world: &mut crate::World) -> i32 {
    let mut id = 0u32;
    let result = host.read_u32(&mut id);
    if result != 0 {
        return result;
    }
    let mut p = host.install_route(goal, RouteChange::Replace(Held::Saved(id)), sim_world);
    let mut point = 0u32;
    let mut result = host.read_u32(&mut point);
    if result == 0 {
        p.target = Held::Saved(point);
        let mut forward = p.forward;
        result = host.read_bool(&mut forward);
        p.forward = forward;
    }
    put(host, goal, p, sim_world);
    result
}

/// `RepairPointers`: the point's unit from its id (referenced), then the group from the point's player by its id
/// (referenced); 3 when the point or the group is gone.
pub fn repair(goal: GoalId, host: &mut dyn PatrolHost, sim_world: &mut crate::World) -> i32 {
    host.repair_route(goal, sim_world)
}

impl Patrol {
    fn restore(&mut self, retain: impl FnOnce(u32, u32) -> (Option<UnitHandle>, Option<PatrolGroupId>)) -> i32 {
        let point = self.target.saved_id();
        let route = self.group.saved_id();
        let (unit, group) = if point == u32::MAX { (None, None) } else { retain(point, route) };
        self.target = Held::of(unit);
        self.group = Held::of(group);
        if unit.is_none() || (route != u32::MAX && group.is_none()) {
            3
        } else {
            0
        }
    }
}

pub(super) fn restore(world: &mut crate::World, goal: GoalId) -> i32 {
    use super::player::PlayerQuery;
    let mut patrol = match world.goals().kind_state(goal) {
        Some(GoalKind::Patrol(p)) => *p,
        _ => Patrol { group: Held::None, target: Held::None, forward: true },
    };
    let status = patrol.restore(|point, route| {
        let unit = UnitHandle::from_raw(super::ffi::UnitLookup::Live.resolve_in(world, point));
        super::step::UnitStep::for_tick(world, unit).retain();
        if unit.is_none() || route == u32::MAX {
            return (unit, None);
        }
        let group = super::player_body::PatrolById(route)
            .query_in(world, super::player_units::Roster::OwnerOf(UnitHandle::opt_u64(unit)));
        if let Some(group) = group {
            world.patrol_groups_mut().get_mut(group).expect("live patrol group handle").retain();
        }
        (unit, group)
    });
    world.goals_mut().set_kind_state(goal, GoalKind::Patrol(patrol));
    status
}

/// The out-of-synch dump (the group's id, the point's id, the direction; the base goal's dump is empty).
pub fn dump(goal: GoalId, host: &mut dyn PatrolHost, sim_world: &crate::World) {
    let (p, details) = host.details(goal, RouteInfo::Identity, sim_world);
    let id = details.id as i32;
    host.append(&format!("OUT OF SYNCH DUMP:  EEUGPatrol - Patrol Group ID is {id}\n"));
    let point = match p.target {
        Held::Object(t) => host.unit_id(t, sim_world),
        _ => u32::MAX,
    };
    host.append(&format!("OUT OF SYNCH DUMP:  EEUGPatrol - Current Patrol Point #{}\n", hex8(point)));
    host.append(&format!("OUT OF SYNCH DUMP:  EEUGPatrol - Going Forward Flag is {}\n", i32::from(p.forward)));
}

/// `GetDebugLine`: "pat <points>:".
pub fn debug_line(goal: GoalId, host: &mut dyn PatrolHost, sim_world: &crate::World) {
    let count = host.details(goal, RouteInfo::Count, sim_world).1.count as i32;
    host.append(&format!("pat {count}:"));
}

/// `GetDebugText`: the point count, then each point's tile.
pub fn debug_text(goal: GoalId, host: &mut dyn PatrolHost, sim_world: &crate::World) {
    let (p, details) = host.details(goal, RouteInfo::Tiles, sim_world);
    let count = details.count as i32;
    host.append(&format!("Patrol\nPatrol Points: {count}"));
    if p.group.object().is_none() {
        return;
    }
    host.append("Patrol Points: ( ");
    for (x, y) in details.tiles {
        host.append(&format!("{{{},{}}} ", x as i32, y as i32));
    }
    host.append(" )\n");
}

/// These operations consume the current body immediately. None can read
/// the goal after first invoking a callback.
pub(super) enum PatrolRead {
    Clone,
    Location,
    Destination,
    PatrolTarget,
    PatrolGroup,
}
impl PatrolRead {
    pub(super) fn for_action(action: GoalAction) -> Option<Self> {
        Some(match action {
            GoalAction::Clone => Self::Clone,
            GoalAction::Location => Self::Location,
            GoalAction::Destination => Self::Destination,
            GoalAction::PatrolTarget => Self::PatrolTarget,
            GoalAction::PatrolGroup => Self::PatrolGroup,
            _ => return None,
        })
    }

    pub(super) fn run(
        self,
        p: Patrol,
        args: GoalArgs,
        io: &mut EeUnitsGoalIo,
        host: &mut dyn PatrolHost,
        sim_world: &mut crate::World,
    ) -> i64 {
        match self {
            Self::Clone => io.goal = Some(host.copy_route(p, args.copy(), sim_world)),
            Self::Location | Self::Destination => {
                if let Some(target) = p.target_handle() {
                    let p = host.unit_position(target, sim_world);
                    io.f[..3].copy_from_slice(&p);
                }
                if let (Self::Destination, Some(unit)) = (self, args.unit()) {
                    super::rust_goal::Destination::GroupOnly.reserve(
                        host,
                        unit,
                        [io.f[0], io.f[1], io.f[2]],
                        sim_world,
                    );
                }
            }
            Self::PatrolTarget => return UnitHandle::opt_u64(p.target_handle()) as i64,
            Self::PatrolGroup => return p.group_handle().map_or(0, PatrolGroupId::to_raw) as i64,
        }
        0
    }
}

/// The goal's body `op` (rust_goal.rs `GoalAction`).
pub fn body(
    op: GoalAction,
    goal: GoalId,
    args: GoalArgs,
    io: &mut EeUnitsGoalIo,
    host: &mut dyn PatrolHost,
    sim_world: &mut crate::World,
) -> i64 {
    use crate::units::rust_goal::*;
    if let Some(read) = PatrolRead::for_action(op) {
        return read.run(state(host, goal, sim_world), args, io, host, sim_world);
    }
    match (op, args.unit()) {
        (GoalAction::PatrolNewEmpty, _) => create_empty(goal, host, sim_world),
        (GoalAction::NewPatrol, _) => {
            let (group, point) = args.route();
            create(goal, group, point, host, sim_world);
        }
        (GoalAction::Destroy, _) => destroy(goal, host, sim_world),
        (GoalAction::PatrolSetGroup, _) => set_group(goal, args.route().0, host, sim_world),
        (GoalAction::Checksum, _) => return checksum(goal, host, sim_world),
        (GoalAction::Dump, _) => dump(goal, host, sim_world),
        (GoalAction::DebugLine, _) => debug_line(goal, host, sim_world),
        (GoalAction::DebugText, _) => debug_text(goal, host, sim_world),
        (GoalAction::StartAction, _) => return ACTION_GET_NEXT_PATROL_POINT,
        (GoalAction::Step, Some(unit)) => step(goal, unit, host, sim_world),
        (GoalAction::Start, Some(unit)) => start(goal, unit, host, sim_world),
        (GoalAction::Save, _) => return i64::from(save(goal, host, sim_world)),
        (GoalAction::Load, _) => return i64::from(load(goal, host, sim_world)),
        (GoalAction::Repair, _) => return i64::from(repair(goal, host, sim_world)),
        (GoalAction::Evaluate, _) => return i64::from(base_condition(args.event())),
        _ => {}
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A host with one group of points (unit handles in order) and a log.
    #[derive(Default)]
    struct World {
        points: Vec<UnitHandle>,
        tiles: BTreeMap<UnitHandle, (i64, i64)>,
        command: i64,
        log: Vec<String>,
        file: Vec<u32>,
        reads: Vec<u32>,
        text: String,
    }
    const G: PatrolGroupId = PatrolGroupId::from_parts(0x6000, 1);

    impl GoalHost for World {
        fn world_owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
            crate::units::rust_goal::TEST_GOAL_OWNER
        }
        fn reference(&mut self, o: UnitHandle, _sim_world: &mut crate::World) {
            self.log.push(format!("ref {o:x} false"));
        }
        fn dereference(&mut self, o: UnitHandle, _sim_world: &mut crate::World) {
            self.log.push(format!("deref {o:x} false"));
        }
        fn unit_tile(&mut self, u: UnitHandle, _sim_world: &crate::World) -> (i64, i64) {
            *self.tiles.get(&u).unwrap_or(&(0, 0))
        }
        fn unit_id(&mut self, u: UnitHandle, _sim_world: &crate::World) -> u32 {
            u.raw_u64() as u32
        }
        fn unit_valid(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> bool {
            true
        }
        fn unit_command(&mut self, _u: UnitHandle, _sim_world: &crate::World) -> i64 {
            self.command
        }
        fn reset_path_attempts(&mut self, _g: GoalId, _sim_world: &mut crate::World) {
            self.log.push("attempts 0".into());
        }
        fn start_action(&mut self, u: UnitHandle, a: i64, _sim_world: &mut crate::World) {
            self.log.push(format!("start {u:x} {a}"));
        }
        fn write_u32(&mut self, v: u32) -> i32 {
            self.file.push(v);
            0
        }
        fn write_bool(&mut self, v: bool) -> i32 {
            self.file.push(u32::from(v));
            0
        }
        fn read_u32(&mut self, v: &mut u32) -> i32 {
            *v = self.reads.remove(0);
            0
        }
        fn read_bool(&mut self, v: &mut bool) -> i32 {
            *v = self.reads.remove(0) != 0;
            0
        }
        fn unit_position(&mut self, u: UnitHandle, sim_world: &crate::World) -> [f32; 3] {
            let (x, y) = self.unit_tile(u, sim_world);
            [x as f32, y as f32, 0.0]
        }
        fn tile_location(&mut self, x: i64, y: i64, _sim_world: &crate::World) -> [f32; 3] {
            [x as f32, y as f32, 0.0]
        }
        fn tell_group(&mut self, u: UnitHandle, p: [f32; 3]) {
            self.log.push(format!("tell {u:x} {p:?}"));
        }
        fn set_physics_action(&mut self, _u: UnitHandle, _a: i64) {}
        fn set_animation(&mut self, _u: UnitHandle, _a: i64, _sim_world: &mut crate::World) {}
        fn drop_path(&mut self, _u: UnitHandle) {}
        fn new_goal(&mut self, _k: u8, _a: bool, _sim_world: &mut crate::World) -> GoalId {
            GoalId::fixture(0x7a7e_0f00)
        }
        fn file_open(&mut self) -> bool {
            true
        }
        fn write_i32(&mut self, v: i32) -> i32 {
            self.file.push(v as u32);
            0
        }
        fn read_i32(&mut self, v: &mut i32) -> i32 {
            *v = self.reads.remove(0) as i32;
            0
        }
        fn append(&mut self, t: &str) {
            self.text.push_str(t);
        }
        fn append_class_name(&mut self, _u: UnitHandle, _sim_world: &crate::World) {}
    }

    #[test]
    fn checkpoint_rebinds_a_route_and_current_point_only_on_fresh_install() {
        use crate::units::patrol_group::EeUnitsPatrolGroup;
        let mut world = crate::World::new();
        let (key, target) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let route = world.patrol_groups_mut().alloc(EeUnitsPatrolGroup::for_test(vec![UnitHandle::from_u64(target).unwrap()]));
        let before = world.units().holders(key).unwrap();
        let patrol = Patrol::from_checkpoint(&mut world, route, Some(key), false, true);
        assert_eq!(patrol.live_handles(), Some((route, UnitHandle::from_u64(target), false)));
        let resumed = Patrol::from_checkpoint(&mut world, route, Some(key), true, false);
        assert_eq!(resumed.live_handles(), Some((route, UnitHandle::from_u64(target), true)));
        assert_eq!(world.units().holders(key), Some(before + 1));
        assert!(matches!(Release::Group(route).prepare_in(&mut world),
            ControlFlow::Continue((_, points)) if points == [UnitHandle::from_u64(target).unwrap()]));
    }

    #[test]
    fn checkpoint_distinguishes_unstarted_patrol_from_pending_repair() {
        let mut world = crate::World::new();
        let route = world.patrol_groups_mut().alloc(Default::default());
        let mut patrol = Patrol::from_checkpoint(&mut world, route, None, false, true);
        assert_eq!(patrol.live_handles(), Some((route, None, false)));
        patrol.target = Held::Saved(17);
        assert_eq!(patrol.live_handles(), None);
        patrol.group = Held::Saved(0);
        patrol.target = Held::None;
        assert_eq!(patrol.live_handles(), None);
        assert_eq!(Release::Group(route).prepare_in(&mut world), ControlFlow::Break(true));
    }

    #[test]
    fn changing_routes_preserves_the_existing_point_reference() {
        let mut world = crate::World::new();
        let (key, target) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let goal = world.goals_mut().alloc(crate::units::rust_goal::GOAL_PATROL, false, 0);
        let before = world.units().holders(key).unwrap();
        let mut patrol =
            Patrol { group: Held::None, target: Held::Object(UnitHandle::from_u64(target).unwrap()), forward: false };
        InstallRoute { goal, patrol, retain_point: true }.prepare_in(&mut world);
        let group =
            world.patrol_groups_mut().alloc(crate::units::patrol_group::EeUnitsPatrolGroup::for_test(vec![UnitHandle::from_u64(target).unwrap()]));
        patrol.group = Held::Object(group);
        let assign = RoutePass::Begin { goal, change: RouteChange::Replace(patrol.group) };
        assert!(matches!(assign.prepare_in(&mut world),ControlFlow::Break(p) if p==patrol));
        let swap = RoutePass::Begin { goal, change: RouteChange::Replace(Held::Saved(42)) };
        let ControlFlow::Continue((resume, points)) = swap.prepare_in(&mut world) else {
            panic!("points should detach")
        };
        assert_eq!(points, [UnitHandle::from_u64(target).unwrap()]);
        assert!(world.patrol_groups().get(group).is_some());
        assert_eq!(group_in(&world, goal), Some(group));
        patrol.group = Held::Saved(42);
        assert!(matches!(resume.prepare_in(&mut world),ControlFlow::Break(p) if p==patrol));
        assert!(world.patrol_groups().get(group).is_none());
        assert_eq!(world.units().holders(key), Some(before + 1));
        assert_eq!(RouteInfo::Identity.read(crate::units::goal_obj::GoalRecord::in_world(&world, goal)).0, patrol);
    }

    #[test]
    fn patrol_checksum_captures_the_signed_point_id_with_its_route() {
        use crate::units::goal_obj::{goal_new_in, invoke_in, GoalRecord};
        let mut world = crate::World::new();
        world.goals_mut().enable_fixture_orders();
        let mut point = Box::new(crate::world::Unit::new(true));
        point.rts.mUnitID = u32::MAX - 1;
        let (key, unit) = world.units_mut().insert(point, false);
        let group =
            world.patrol_groups_mut().alloc(crate::units::patrol_group::EeUnitsPatrolGroup::for_test(vec![UnitHandle::from_u64(unit).unwrap()]));
        let id = world.patrol_groups().get(group).unwrap().id() as i32;
        let goal = goal_new_in(&mut world, crate::units::rust_goal::GOAL_PATROL, false, 0);
        world.goals_mut().set_kind_state(
            goal,
            GoalKind::Patrol(Patrol {
                group: Held::Object(group),
                target: Held::Object(UnitHandle::from_u64(unit).unwrap()),
                forward: true,
            }),
        );
        let (_, _, prepared) = GoalRecord::in_world(&world, goal).prepare(Some(goal), GoalAction::Checksum);
        world.units_mut().get_mut(key).unwrap().rts.mUnitID = 20;
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| prepared.invoke_in(
                &owner,
                GoalArgs::None,
                sim_world
            )),
            i64::from(id) - 1
        );
        assert_eq!(
            (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| invoke_in(
                &owner,
                goal,
                GoalAction::Checksum,
                GoalArgs::None,
                sim_world
            )),
            i64::from(id) + 21
        );
    }

    #[test]
    fn the_empty_patrol_and_its_goal_share_the_same_world() {
        let mut world = crate::World::new();
        let goal = crate::units::goal_obj::goal_new_in(&mut world, crate::units::rust_goal::GOAL_PATROL, false, 0);
        NewPatrol(goal).prepare_in(&mut world);
        let Some(GoalKind::Patrol(state)) = world.goals().kind_state(goal) else { panic!("patrol state") };
        let route = world.patrol_groups().get(state.group.object().unwrap()).unwrap();
        assert!(route.points().is_empty());
        assert!(state.forward);
        assert_eq!(state.target_handle(), None);
        assert_eq!(world.patrol_groups().len(), 1);
    }

    #[test]
    fn town_patrol_and_its_clone_retain_the_last_and_previous_points_in_the_same_world() {
        let mut world = crate::World::new();
        world.goals_mut().enable_fixture_orders();
        let (a, first) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let (b, last) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let group = world
            .patrol_groups_mut()
            .alloc(crate::units::patrol_group::EeUnitsPatrolGroup::for_test([first, last].map(|p| UnitHandle::from_u64(p).unwrap()).to_vec()));
        let before = (world.units().holders(a).unwrap(), world.units().holders(b).unwrap());
        let original = GoalSeed::TownPatrol(group).insert_in(&mut world, true).unwrap();
        assert_eq!(order_point(&world, original), UnitHandle::from_u64(last));
        assert_eq!(world.units().holders(b), Some(before.1 + 1));
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let copy = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| crate::units::goal_obj::clone_goal_in(&owner, original, sim_world));
        let world = owner.0.lock().unwrap();
        assert_ne!(copy, Some(original));
        assert_eq!(group_in(&world, copy), Some(group));
        assert_eq!(order_point(&world, copy), UnitHandle::from_u64(first));
        assert!(world.goals().get(copy).unwrap().b1c);
        assert_eq!(world.units().holders(a), Some(before.0 + 1));
        assert_eq!(world.units().holders(b), Some(before.1 + 1));
    }

    #[test]
    fn a_turn_releases_before_retargeting_and_only_yields_for_the_last_holder() {
        for retained in [false, true] {
            let mut world = crate::World::new();
            let mut actor = Box::new(crate::world::Unit::new(true));
            actor.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            actor.complex.mCommand =
                Some(crate::units::script::fixture_command(&mut world, ACTION_GET_NEXT_PATROL_POINT as u32));
            let (_, unit) = world.units_mut().insert(actor, true);
            let (first_id, first) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), true);
            let (last_id, last) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), true);
            let group = world
                .patrol_groups_mut()
                .alloc(crate::units::patrol_group::EeUnitsPatrolGroup::for_test([first, last].map(|p| UnitHandle::from_u64(p).unwrap()).to_vec()));
            let goal = crate::units::goal_obj::goal_new_in(&mut world, crate::units::rust_goal::GOAL_PATROL, false, 0);
            let patrol = Patrol {
                group: Held::Object(group),
                target: Held::Object(UnitHandle::from_u64(last).unwrap()),
                forward: true,
            };
            world.goals_mut().set_kind_state(goal, GoalKind::Patrol(patrol));
            world.goals_mut().get_mut(goal).unwrap().path_attempts = 7;
            if retained {
                world.units_mut().add_holder(last_id);
            }
            let result =
                PointChange::Begin { goal, unit: UnitHandle::from_u64(unit).unwrap(), movement: PatrolMove::Step }
                    .prepare_in(&mut world);
            if retained {
                assert!(matches!(result, ControlFlow::Break(true)));
                assert_eq!(world.units().holders(last_id), Some(1));
            } else {
                let ControlFlow::Continue((release, selection)) = result else { panic!("expected a final release") };
                assert_eq!(release.unit, crate::ids::UnitHandle::from_u64(last));
                let turned = Patrol { forward: false, ..patrol };
                assert!(matches!(world.goals().kind_state(goal),Some(GoalKind::Patrol(current)) if *current==turned));
                assert_eq!(world.goals().get(goal).unwrap().path_attempts, 7);
                assert_eq!(world.units().holders(first_id), Some(1));
                world.units_mut().remove(last_id);
                assert!(matches!(PointChange::Resume(selection).prepare_in(&mut world), ControlFlow::Break(true)));
            }
            assert_eq!(order_point(&world, goal), UnitHandle::from_u64(first));
            assert_eq!(world.units().holders(first_id), Some(2));
            assert_eq!(world.goals().get(goal).unwrap().path_attempts, 0);
        }
    }

    #[test]
    fn a_patrol_reads_its_points_and_turns_back_in_the_goal_world() {
        let mut world = crate::World::new();
        let mut actor = Box::new(crate::world::Unit::new(true));
        actor.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        actor.complex.mCommand =
            Some(crate::units::script::fixture_command(&mut world, ACTION_GET_NEXT_PATROL_POINT as u32));
        actor.rts.mTileX = 12;
        let (_, mover) = world.units_mut().insert(actor, true);
        let point = |world: &mut crate::World, x| {
            let mut p = Box::new(crate::world::Unit::new(true));
            p.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            p.rts.mTileX = x;
            UnitHandle::from_u64(world.units_mut().insert(p, true).1).unwrap()
        };
        let first = point(&mut world, 8);
        let last = point(&mut world, 12);
        let goal = crate::units::goal_obj::goal_new_in(&mut world, crate::units::rust_goal::GOAL_PATROL, false, 0);
        for points in [vec![last], vec![first, last]] {
            let count = points.len();
            let group =
                world.patrol_groups_mut().alloc(crate::units::patrol_group::EeUnitsPatrolGroup::for_test(points));
            let p = Patrol {
                group: Held::Object(group),
                target: Held::Object(last),
                forward: true,
            };
            world.goals_mut().set_kind_state(goal, GoalKind::Patrol(p));
            let (status, details) = RouteInfo::Tiles.read(crate::units::goal_obj::GoalRecord::in_world(&world, goal));
            assert_eq!(status, p);
            assert_eq!(details.tiles.len(), count);
            assert_eq!(details.count, count as u32);
            let step = Advance { goal, unit: UnitHandle::from_u64(mover).unwrap() }.prepare_in(&mut world);
            if count == 1 {
                assert!(step.is_none());
            } else {
                assert_eq!(step, Some((Patrol { forward: false, ..p }, UnitHandle::from_u64(first).unwrap())));
                let before = world.units().get_by_handle(first).unwrap().reference_count;
                world.goals_mut().enable_fixture_orders();
                let copy = GoalSeed::CopyPatrol(p).insert_in(&mut world, true).unwrap();
                assert_eq!(group_in(&world, copy), Some(group));
                assert_eq!(order_point(&world, copy), UnitHandle::from_u64(first));
                assert!(world.goals().get(copy).unwrap().b1c);
                assert_eq!(world.units().get_by_handle(first).unwrap().reference_count, before + 1);
                // The release callback observes the old point with the new direction.
                let (patrol, next) = step.unwrap();
                assert!(matches!(world.goals().kind_state(goal),Some(GoalKind::Patrol(current)) if *current==patrol));
                assert_eq!(patrol.target.object(), UnitHandle::from_u64(last));
                world.goals_mut().get_mut(goal).unwrap().path_attempts = 7;
                assert!(SelectPoint { goal, patrol, point: PatrolPoint::Next(next) }.prepare_in(&mut world));
                assert_eq!(order_point(&world, goal), UnitHandle::from_u64(first));
                assert_eq!(world.units().get_by_handle(first).unwrap().reference_count, before + 2);
                assert_eq!(world.goals().get(goal).unwrap().path_attempts, 0);
            }
        }
    }

    impl World {
        fn select_point(
            &mut self,
            goal: GoalId,
            mut p: Patrol,
            point: PatrolPoint,
            sim_world: &mut crate::World,
        ) -> bool {
            let next = match point {
                PatrolPoint::Nearest { unit } => {
                    p.target = Held::None;
                    put(self, goal, p, sim_world);
                    let (x, y) = self.unit_tile(unit, sim_world);
                    self.group_nearest(x, y)
                }
                PatrolPoint::Next(next) => Some(next),
            };
            let Some(next) = next else { return false };
            p.target = Held::Object(next);
            put(self, goal, p, sim_world);
            self.reference(next, sim_world);
            if matches!(point, PatrolPoint::Next(_)) {
                self.reset_path_attempts(goal, sim_world);
            }
            true
        }
        fn advance(
            &mut self,
            goal: GoalId,
            unit: UnitHandle,
            sim_world: &mut crate::World,
        ) -> Option<(Patrol, UnitHandle)> {
            if self.unit_command(unit, sim_world) != ACTION_GET_NEXT_PATROL_POINT {
                return None;
            }
            let patrol = state(self, goal, sim_world);
            let Held::Object(_) = patrol.group else { return None };
            let current = patrol.target.object();
            if self.points.len() == 1
                && current.is_some_and(|point| self.unit_tile(unit, sim_world) == self.unit_tile(point, sim_world))
            {
                return None;
            }
            let (p, next) =
                patrol.advance(|forward| if forward { self.group_next(current) } else { self.group_previous(current) });
            if next.is_none() || current.is_some() {
                put(self, goal, p, sim_world);
            }
            next.map(|next| (p, next))
        }
    }

    impl PatrolHost for World {
        fn details(&mut self, goal: GoalId, info: RouteInfo, sim_world: &crate::World) -> (Patrol, RouteDetails) {
            let p = state(self, goal, sim_world);
            let group = p.group.object();
            let mut d = RouteDetails::default();
            if matches!(info, RouteInfo::Identity) {
                d.id = self.group_id();
            } else if group.is_some() {
                d.count = self.points.len() as u32;
                if matches!(info, RouteInfo::SavedId) && d.count != 0 {
                    d.id = self.group_id();
                }
                if matches!(info, RouteInfo::Tiles) {
                    for point in self.points.clone() {
                        d.tiles.push(self.unit_tile(point, sim_world));
                    }
                }
            }
            (p, d)
        }
        fn choose_point(
            &mut self,
            goal: GoalId,
            unit: UnitHandle,
            movement: PatrolMove,
            sim_world: &mut crate::World,
        ) -> bool {
            let (p, point) = match movement {
                PatrolMove::Start => (state(self, goal, sim_world), PatrolPoint::Nearest { unit }),
                PatrolMove::Step => {
                    let Some((p, next)) = self.advance(goal, unit, sim_world) else { return false };
                    (p, PatrolPoint::Next(next))
                }
            };
            if let Held::Object(old) = p.target {
                self.dereference(old, sim_world);
            }
            self.select_point(goal, p, point, sim_world)
        }

        fn release_route(&mut self, group: PatrolGroupId, _sim_world: &mut crate::World) {
            self.log.push(format!("deref {:x} true", group.index()));
        }
        fn install_route(&mut self, goal: GoalId, change: RouteChange, sim_world: &mut crate::World) -> Patrol {
            let (patrol, retain_point) = match change {
                RouteChange::Create(patrol) => (patrol, true),
                RouteChange::Replace(group) => {
                    let mut p = state(self, goal, sim_world);
                    if let Held::Object(old) = p.group {
                        self.release_route(old, sim_world);
                    }
                    p.group = group;
                    (p, false)
                }
            };
            if let Held::Object(group) = patrol.group {
                self.log.push(format!("ref {:x} true", group.index()));
            }
            if retain_point {
                if let Held::Object(point) = patrol.target {
                    self.reference(point, sim_world);
                }
            }
            put(self, goal, patrol, sim_world);
            patrol
        }
        fn attach_empty(&mut self, goal: GoalId, sim_world: &mut crate::World) {
            let group = self.new_group();
            put(self, goal, Patrol::empty(group), sim_world);
        }
        fn copy_route(&mut self, p: Patrol, arg: bool, sim_world: &mut crate::World) -> GoalId {
            let group = p.group.object();
            let start = group.and_then(|_| self.group_previous(p.target.object()));
            let copy = self.new_goal(super::super::rust_goal::GOAL_PATROL, arg, sim_world);
            create(copy, group, start, self, sim_world);
            copy
        }
        fn repair_route(&mut self, goal: GoalId, sim_world: &mut crate::World) -> i32 {
            let mut patrol = state(self, goal, sim_world);
            let result = patrol.restore(|point, id| {
                let Some(unit) = UnitHandle::from_u64(u64::from(point)) else { return (None, None) };
                self.reference(unit, sim_world);
                let group = (id == 7).then_some(G);
                if let Some(group) = group {
                    self.log.push(format!("ref {:x} true", group.index()));
                }
                (Some(unit), group)
            });
            put(self, goal, patrol, sim_world);
            result
        }
    }
    impl World {
        fn new_group(&mut self) -> PatrolGroupId {
            self.log.push("new group".into());
            G
        }
        fn group_next(&self, point: Option<UnitHandle>) -> Option<UnitHandle> {
            let next = point.map_or(0, |point| self.points.iter().position(|p| *p == point).unwrap() + 1);
            self.points.get(next).copied()
        }
        fn group_previous(&self, point: Option<UnitHandle>) -> Option<UnitHandle> {
            let end = point.map_or(self.points.len(), |point| self.points.iter().position(|p| *p == point).unwrap());
            self.points[..end].last().copied()
        }
        fn group_id(&self) -> u32 {
            7
        }
        fn group_nearest(&self, x: i64, _y: i64) -> Option<UnitHandle> {
            self.points.iter().copied().min_by_key(|p| (self.tiles[p].0 - x).abs())
        }
    }

    fn world() -> World {
        let mut w = World {
            points: UnitHandle::known([0x101, 0x102, 0x103]).to_vec(),
            command: ACTION_GET_NEXT_PATROL_POINT,
            ..Default::default()
        };
        for (i, p) in w.points.iter().enumerate() {
            w.tiles.insert(*p, (10 * i as i64, 0));
        }
        w
    }

    #[test]
    fn repair_retains_the_live_point_even_when_the_route_is_missing() {
        use crate::units::player_lists::PlayerList;
        let mut world = crate::World::new();
        let pid = crate::ids::PlayerId::new(1).unwrap();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mPlayer = Some(pid);
        let (key, handle) = world.units_mut().insert(unit, true);
        world.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(12, handle)], false);
        let group = super::super::patrol_group::new_group_in(world.patrol_groups_mut());
        let route = world.patrol_groups().get(group).unwrap().id();
        let mut player = Box::new(crate::world::Player::new());
        player.lists = Some(Box::default());
        player.lists.as_mut().unwrap()[PlayerList::Patrols].push(group.to_raw());
        world.set_player(pid, player);
        let before = world.units().holders(key).unwrap();
        for (index, (saved, expected, result)) in
            [(route, Some(group), 0), (route + 1, None, 3), (u32::MAX, None, 0)]
                .into_iter()
                .enumerate()
        {
            let goal = world.goals_mut().alloc(crate::units::rust_goal::GOAL_PATROL, false, 0);
            let p = Patrol { group: Held::Saved(saved), target: Held::Saved(12), forward: false };
            world.goals_mut().set_kind_state(goal, GoalKind::Patrol(p));
            assert_eq!(restore(&mut world, goal), result);
            assert_eq!(group_in(&world, goal), expected);
            assert_eq!(order_point(&world, goal), UnitHandle::from_u64(handle));
            assert_eq!(world.units().holders(key), Some(before + index as u32 + 1));
        }
    }

    #[test]
    fn order_uses_current_point_then_last_live_route_point() {
        let mut w = crate::World::new();
        let route = crate::units::patrol_group::EeUnitsPatrolGroup::for_test(UnitHandle::known([11, 22, 33]).to_vec());
        let group = w.patrol_groups_mut().alloc(route);
        let goal = w.goals_mut().alloc(9, false, 0);
        let mut p =
            Patrol { group: Held::Object(group), target: Held::Object(UnitHandle::fixture(11)), forward: false };
        w.goals_mut().set_kind_state(goal, GoalKind::Patrol(p));
        assert_eq!(order_point(&w, goal), Some(UnitHandle::fixture(11)));
        p.target = Held::None;
        w.goals_mut().set_kind_state(goal, GoalKind::Patrol(p));
        assert_eq!(order_point(&w, goal), Some(UnitHandle::fixture(33)));
        w.patrol_groups_mut().remove(group);
        assert_eq!(order_point(&w, goal), None);
        assert!(matches!(w.goals_mut().take_kind_state(goal),Some(GoalKind::Patrol(old)) if old==p));
        assert_eq!(order_point(&w, goal), None);
    }

    #[test]
    fn the_patrol_walks_and_turns_back() {
        let sim_world = &mut crate::World::new();
        let goal = GoalId::fixture(0x7a7e_0001);
        let mut w = world();
        create(goal, Some(G), Some(UnitHandle::fixture(0x101)), &mut w, sim_world);
        w.log.clear();
        // forward to the end, then back
        let mut seen = vec![];
        for _ in 0..5 {
            step(goal, UnitHandle::fixture(0x900), &mut w, sim_world);
            seen.push(target(goal, sim_world));
        }
        assert_eq!(seen, UnitHandle::known([0x102, 0x103, 0x102, 0x101, 0x102]).map(Some));
        assert!(forward(goal, sim_world));
        // each move: the old point released, the new one held, the attempts reset, the unit moving
        assert_eq!(&w.log[..4], ["deref 101 false", "ref 102 false", "attempts 0", "start 900 8000"]);
        // another command: nothing
        w.command = 5000;
        w.log.clear();
        step(goal, UnitHandle::fixture(0x900), &mut w, sim_world);
        assert!(w.log.is_empty());
        destroy(goal, &mut w, sim_world);
        assert_eq!(w.log, ["deref 6000 true", "deref 102 false"]);
        assert_eq!(target(goal, sim_world), None);
    }

    #[test]
    fn a_one_point_patrol_reached_stays() {
        let sim_world = &mut crate::World::new();
        let goal = GoalId::fixture(0x7a7e_0002);
        let mut w = world();
        w.points = vec![UnitHandle::fixture(0x101)];
        w.tiles.insert(UnitHandle::fixture(0x900), (0, 0));
        create(goal, Some(G), Some(UnitHandle::fixture(0x101)), &mut w, sim_world);
        w.log.clear();
        step(goal, UnitHandle::fixture(0x900), &mut w, sim_world);
        assert!(w.log.is_empty());
        destroy(goal, &mut w, sim_world);
    }

    #[test]
    fn the_texts_and_the_dispatcher() {
        let sim_world = &mut crate::World::new();
        use crate::units::rust_goal::*;
        let goal = GoalId::fixture(0x7a7e_0006);
        let mut w = world();
        let mut io = EeUnitsGoalIo::default();
        body(
            GoalAction::NewPatrol,
            goal,
            GoalArgs::Route { group: Some(G), point: Some(UnitHandle::fixture(0x102)) },
            &mut io,
            &mut w,
            sim_world,
        );
        body(GoalAction::Dump, goal, GoalArgs::None, &mut io, &mut w, sim_world);
        assert_eq!(
            w.text,
            "OUT OF SYNCH DUMP:  EEUGPatrol - Patrol Group ID is 7\n\
             OUT OF SYNCH DUMP:  EEUGPatrol - Current Patrol Point #00000102\n\
             OUT OF SYNCH DUMP:  EEUGPatrol - Going Forward Flag is 1\n"
        );
        w.text.clear();
        body(GoalAction::DebugLine, goal, GoalArgs::None, &mut io, &mut w, sim_world);
        body(GoalAction::DebugText, goal, GoalArgs::None, &mut io, &mut w, sim_world);
        assert_eq!(w.text, "pat 3:Patrol\nPatrol Points: 3Patrol Points: ( {0,0} {10,0} {20,0}  )\n");
        assert_eq!(body(GoalAction::StartAction, goal, GoalArgs::None, &mut io, &mut w, sim_world), 8020);
        assert_eq!(
            body(
                GoalAction::Evaluate,
                goal,
                GoalArgs::Event(Some(UnitHandle::fixture(0x900)), 9014),
                &mut io,
                &mut w,
                sim_world
            ),
            1
        );
        assert_eq!(
            body(
                GoalAction::Evaluate,
                goal,
                GoalArgs::Event(Some(UnitHandle::fixture(0x900)), 2003),
                &mut io,
                &mut w,
                sim_world
            ),
            0
        );
        body(
            GoalAction::Destination,
            goal,
            GoalArgs::Unit(Some(UnitHandle::fixture(0x900))),
            &mut io,
            &mut w,
            sim_world,
        );
        assert_eq!(io.f[..3], [10.0, 0.0, 0.0]);
        assert_eq!(w.log.last().unwrap(), "tell 900 [10.0, 0.0, 0.0]");
        // the copy starts at the point before the current one, in the same group
        body(GoalAction::Clone, goal, GoalArgs::Copy(true), &mut io, &mut w, sim_world);
        let copy = io.goal.unwrap();
        assert_eq!((group(copy, sim_world), target(copy, sim_world)), (Some(G), Some(UnitHandle::fixture(0x101))));
        // no group: no text past the count
        let empty = GoalId::fixture(0x7a7e_0007);
        create(empty, None, None, &mut w, sim_world);
        w.text.clear();
        debug_text(empty, &mut w, sim_world);
        assert_eq!(w.text, "Patrol\nPatrol Points: 0");
        for g in [goal, copy, empty] {
            destroy(g, &mut w, sim_world);
        }
    }

    #[test]
    fn start_clone_checksum_save_load_repair() {
        let sim_world = &mut crate::World::new();
        let goal = GoalId::fixture(0x7a7e_0003);
        let mut w = world();
        create_empty(goal, &mut w, sim_world);
        assert_eq!(group(goal, sim_world), Some(G));
        // the start picks the nearest point
        w.tiles.insert(UnitHandle::fixture(0x900), (19, 0));
        start(goal, UnitHandle::fixture(0x900), &mut w, sim_world);
        assert_eq!(target(goal, sim_world), Some(UnitHandle::fixture(0x103)));
        assert_eq!(w.group_previous(target(goal, sim_world)), Some(UnitHandle::fixture(0x102)));
        assert_eq!(checksum(goal, &mut w, sim_world), 7 + 0x103 + 1);
        save(goal, &mut w, sim_world);
        assert_eq!(w.file, vec![7, 0x103, 1]);
        // load into another goal: the ids, then the repair resolves them
        let other = GoalId::fixture(0x7a7e_0004);
        create_empty(other, &mut w, sim_world);
        w.reads = vec![7, 0x102, 0];
        w.log.clear();
        assert_eq!(load(other, &mut w, sim_world), 0);
        assert_eq!(w.log, ["deref 6000 true"]);
        assert_eq!((target(other, sim_world), group(other, sim_world), forward(other, sim_world)), (None, None, false));
        assert_eq!(repair(other, &mut w, sim_world), 0);
        assert_eq!((target(other, sim_world), group(other, sim_world)), (Some(UnitHandle::fixture(0x102)), Some(G)));
        // a saved point of -1: none, status 3
        let third = GoalId::fixture(0x7a7e_0005);
        create_empty(third, &mut w, sim_world);
        w.reads = vec![u32::MAX, u32::MAX, 1];
        load(third, &mut w, sim_world);
        assert_eq!(repair(third, &mut w, sim_world), 3);
        for g in [goal, other, third] {
            destroy(g, &mut w, sim_world);
        }
    }
}
