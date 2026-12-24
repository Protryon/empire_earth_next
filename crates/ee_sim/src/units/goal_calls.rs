//! Operations on generational goal keys.
use super::goal_spec::{make_from, Construction};
use crate::ids::{GoalId, PatrolGroupId, PlayerHandle, UnitHandle};
use crate::unit_ids::EEUnitGoalKind;
use crate::units::goal_obj::{GoalMutation, GoalSeed, UnloadOrder};
use crate::units::location::EeUnitsLocationGoal;
use crate::units::rust_goal::EeUnitsGoalIo;
use crate::units::rust_goal::{GoalAction, GoalArgs};
use ee_base::math::types::Ge3DPoint;

/// Lua worker facts use the current goal, which can differ from the active
/// goal. Keep the site query lazy so it only runs for stalled builders.
#[derive(Default)]
pub(crate) struct WorkerTarget {
    pub(crate) unit: Option<UnitHandle>,
    pub(crate) gather_waiting: Option<bool>,
    site: Option<(Option<PlayerHandle>, i32)>,
}

impl WorkerTarget {
    pub(crate) fn read(world: &crate::World, goal: impl Into<Option<GoalId>>) -> Self {
        use crate::world::GoalKind;
        let Some(record) = world.goals().get(goal) else { return Self::default() };
        match (record.kind, &record.state) {
            (EEUnitGoalKind::kGoalGather, state) => {
                let (unit, waiting) = match state {
                    GoalKind::Gather(g) => (g.handles().0, g.waiting),
                    _ => (None, false),
                };
                Self { unit, gather_waiting: Some(waiting), site: None }
            }
            (EEUnitGoalKind::kGoalBuildRepair, GoalKind::Build(b)) => {
                Self { unit: b.target(), site: Some((b.player, b.target_type)), gather_waiting: None }
            }
            (EEUnitGoalKind::kGoalAttackUnit, GoalKind::AttackUnit(a)) => Self { unit: a.target, ..Self::default() },
            _ => Self::default(),
        }
    }

    pub(crate) fn is_build(&self) -> bool {
        self.site.is_some()
    }

    pub(crate) fn site_taken(&self, world: &crate::World) -> bool {
        self.site.is_some_and(|(player, ty)| {
            super::world::site_taken(&mut super::uu_cases::View(world), self.unit, player, ty)
        })
    }
}

/// An answer block with `i[0..3]` set.
fn io3(values: [i64; 3]) -> EeUnitsGoalIo {
    let mut io = EeUnitsGoalIo::default();
    io.i[..3].copy_from_slice(&values);
    io
}

pub fn attack_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    arg: bool,
    attacker: Option<UnitHandle>,
    target: Option<UnitHandle>,
    convert: bool,
    sim_world: &mut crate::World,
) -> GoalId {
    GoalSeed::Attack { attacker, target, convert }
        .allocate_for(owner, arg, sim_world)
        .expect("attack accepts absent targets")
}

pub fn attack_ground_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    arg: bool,
    point: [f32; 3],
    sim_world: &mut crate::World,
) -> GoalId {
    GoalSeed::Ground(point).allocate_for(owner, arg, sim_world).expect("a ground point needs no targets")
}
pub fn calamity_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    arg: bool,
    [source, target]: [Option<UnitHandle>; 2],
    tile: [i32; 2],
    technology: i32,
    sim_world: &mut crate::World,
) -> GoalId {
    GoalSeed::Cast(super::calamity::Cast::new(source, target, tile, technology))
        .allocate_for(owner, arg, sim_world)
        .expect("cast accepts absent targets")
}
pub fn unload_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    arg: bool,
    transport: impl super::unit_queries::UnitAddress,
    tile: [i32; 2],
    sim_world: &mut crate::World,
) -> GoalId {
    make_from(owner, Construction::Unload(UnloadOrder { transport, arg, tile }), sim_world)
        .expect("an unload goal accepts an absent carrier")
}
pub fn gather_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    arg: bool,
    resource: Option<UnitHandle>,
    storage: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> GoalId {
    GoalSeed::Gather { resource, storage }
        .allocate_for(owner, arg, sim_world)
        .expect("a gather goal accepts absent targets")
}

#[cfg(not(test))]
pub(super) fn build_by_worker(
    owner: &dyn crate::world::game_hooks::GameWorld,
    worker: UnitHandle,
    site: UnitHandle,
    sim_world: &mut crate::World,
) -> GoalId {
    GoalSeed::BuildByWorker { worker, target: site }
        .allocate_for(owner, true, sim_world)
        .expect("a build accepts absent targets")
}

pub fn build_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    arg: bool,
    player: Option<PlayerHandle>,
    building: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> GoalId {
    GoalSeed::Build { player, target: building }
        .allocate_for(owner, arg, sim_world)
        .expect("a build accepts absent targets")
}
pub fn heal_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    arg: bool,
    healee: impl super::unit_queries::UnitAddress,
    sim_world: &mut crate::World,
) -> GoalId {
    make_from(owner, Construction::Heal { patient: healee, arg }, sim_world).expect("heal accepts absent targets")
}

pub fn patrol_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    arg: bool,
    group: Option<PatrolGroupId>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> GoalId {
    GoalSeed::PatrolRoute { group, target }
        .allocate_for(owner, arg, sim_world)
        .expect("a patrol accepts absent targets")
}
pub fn empty_patrol_in(world: &mut crate::World, arg: bool) -> GoalId {
    GoalSeed::Patrol.insert_in(world, arg).expect("an empty patrol needs no targets")
}
pub fn explore_in(owner: &dyn crate::world::game_hooks::GameWorld, arg: bool, sim_world: &mut crate::World) -> GoalId {
    GoalSeed::Explore.allocate_for(owner, arg, sim_world).expect("exploration needs no targets")
}
/// `NewLoad`'s order of the units: `std::sort` by `unit_id`, then `std::unique`.
fn sort_load_units_in(units: &crate::world::unit::Units, handles: &mut Vec<UnitHandle>) {
    let id = |u: &UnitHandle| units.get_by_handle(*u).map_or(0, |unit| unit.rts.unit_id);
    crate::units::msvc_sort::sort_by(handles, |a, b| id(a) < id(b));
    handles.dedup();
}

struct LoadOrder<'a> {
    kind: EEUnitGoalKind,
    arg: bool,
    container: Option<UnitHandle>,
    handles: &'a mut Vec<UnitHandle>,
}
impl GoalMutation for LoadOrder<'_> {
    type Pending = super::load::NewManifest;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        if self.handles.len() > 1 {
            sort_load_units_in(world.units(), self.handles);
        }
        let goal = GoalSeed::Bare(self.kind).insert_in(world, self.arg).expect("load goals allow an empty unit list");
        super::load::NewManifest::install(world, goal, self.container, self.handles)
    }
}

/// Resolve the carrier, sort the passengers and retain all distinct holders
/// before the first class callback can change the live registry.
struct RegisteredLoad<'a> {
    kind: EEUnitGoalKind,
    arg: bool,
    carrier: u32,
    passengers: &'a [u32],
}
impl GoalMutation for RegisteredLoad<'_> {
    type Pending = super::load::NewManifest;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let mut handles = super::load::passengers_of(world, self.passengers);
        let container = super::ffi::UnitLookup::Live.resolve_in(world, self.carrier);
        LoadOrder { kind: self.kind, arg: self.arg, container, handles: &mut handles }.prepare_in(world)
    }
}

/// Only new orders yield to the class rendezvous calculation. Existing
/// manifests finish in the same edit that resolves their passenger list.
enum LoadPhase<'a> {
    Registered(RegisteredLoad<'a>),
    New(LoadOrder<'a>),
    Append(super::load::AddPassengers<'a>),
    Publish(super::load::NewManifest),
}

impl GoalMutation for LoadPhase<'_> {
    type Pending = std::ops::ControlFlow<GoalId, super::load::NewManifest>;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        use std::ops::ControlFlow::{Break, Continue};
        match self {
            Self::Registered(order) => Continue(order.prepare_in(world)),
            Self::New(order) => Continue(order.prepare_in(world)),
            Self::Append(passengers) => Break(passengers.prepare_in(world)),
            Self::Publish(manifest) => Break(manifest.publish(world)),
        }
    }
}
impl LoadPhase<'_> {
    fn run(mut self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) -> GoalId {
        use std::ops::ControlFlow::{Break, Continue};
        loop {
            match self.commit_for(owner, sim_world) {
                Break(goal) => return goal,
                Continue(mut manifest) => {
                    manifest.rendezvous(owner, sim_world);
                    self = Self::Publish(manifest);
                }
            }
        }
    }
}

#[cfg(not(test))]
pub(crate) fn append_load_order(
    owner: &dyn crate::world::game_hooks::GameWorld,
    passengers: super::load::AddPassengers<'_>,
    sim_world: &mut crate::World,
) {
    LoadPhase::Append(passengers).run(owner, sim_world);
}

#[cfg(not(test))]
pub(super) fn load_order(
    owner: &dyn crate::world::game_hooks::GameWorld,
    kind: EEUnitGoalKind,
    arg: bool,
    carrier: u32,
    passengers: &[u32],
    sim_world: &mut crate::World,
) -> GoalId {
    LoadPhase::Registered(RegisteredLoad { kind, arg, carrier, passengers }).run(owner, sim_world)
}

pub fn new_load_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    kind: EEUnitGoalKind,
    arg: bool,
    container: Option<UnitHandle>,
    handles: &mut Vec<UnitHandle>,
    sim_world: &mut crate::World,
) -> GoalId {
    LoadPhase::New(LoadOrder { kind, arg, container, handles }).run(owner, sim_world)
}

pub fn goal_call3_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    action: GoalAction,
    goal: impl Into<Option<GoalId>>,
    args: GoalArgs,
    vals: [i64; 3],
    sim_world: &mut crate::World,
) -> i64 {
    let mut io = io3(vals);
    crate::units::goal_obj::invoke_io_in(owner, goal, action, args, &mut io, sim_world)
}

pub fn set_path_attempts_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    value: i32,
    sim_world: &mut crate::World,
) {
    crate::units::rust_goal::GoalUpdate::Attempts { value, explicit_host: false }.apply_for(owner, goal, sim_world);
}

pub fn set_path_attempts_in(world: &mut crate::World, goal: impl Into<Option<GoalId>>, value: i32) {
    crate::units::rust_goal::GoalUpdate::Attempts { value, explicit_host: false }.apply_in(world.goals_mut(), goal);
}

/// The read-only GetGoalLocation used by command markers and displayed paths.
/// Destination is a different operation and may tell the active group.
pub fn visual_location_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> [f32; 3] {
    use crate::world::GoalKind;
    let tile = |(x, y)| world.map().and_then(|map| map.tile_location(x, y)).unwrap_or_default();
    let record = super::goal_obj::GoalRecord::in_world(world, goal);
    match record.kind {
        Some(GoalKind::Location(value)) => value.location,
        Some(GoalKind::Heal(_)) => crate::combat::goal_heal::current_location(record, [0; 3]).map(f32::from_bits),
        Some(GoalKind::AttackGround(value)) => value.target.map(f32::from_bits),
        Some(GoalKind::AttackUnit(value)) => value.location.map(f32::from_bits),
        Some(GoalKind::Build(value)) => value.location,
        Some(GoalKind::Gather(value)) => super::gather::location(*value),
        Some(GoalKind::Load(value)) => value.destination,
        Some(GoalKind::Unload(value)) => tile(value.destination()),
        Some(GoalKind::Explore(value)) => tile(value.tile()),
        Some(GoalKind::Calamity(value)) => value.goal_location_in(world),
        Some(GoalKind::Patrol(value)) => {
            value.target_handle().map_or([0.; 3], |point| super::unit_geom::position_of_in(world, point))
        }
        _ => [0.; 3],
    }
}

/// Resolve only marker targets. The garrison and attack goals hold the
/// unit already, so drawing a segment needs no goal action or new holder.
pub fn visual_target_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> Option<crate::ids::UnitId> {
    use crate::world::GoalKind;
    let order = world.goals().get(goal)?;
    let target = match &order.state {
        GoalKind::Load(load) if order.kind == EEUnitGoalKind::kGoalLoadGarrison => load.container(),
        GoalKind::AttackUnit(attack) if order.kind == EEUnitGoalKind::kGoalAttackUnit => attack.target,
        _ => return None,
    };
    world.units().id_of_handle(target)
}

pub fn location_goal_of_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> EeUnitsLocationGoal {
    crate::units::location::get_in(world, goal)
}

pub fn set_group_movement_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    group_movement: bool,
    sim_world: &mut crate::World,
) {
    crate::units::rust_goal::GoalUpdate::Path(crate::units::location::PathEdit::Movement(group_movement))
        .apply_for(owner, goal, sim_world);
}

pub fn set_group_movement_in(world: &mut crate::World, goal: impl Into<Option<GoalId>>, group_movement: bool) {
    crate::units::location::PathEdit::Movement(group_movement).apply_in(world.goals_mut(), goal);
}

/// `SetLocation(point)`: the record's location.
pub fn location_goal_set_point_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    point: [f32; 3],
    sim_world: &mut crate::World,
) {
    crate::units::rust_goal::GoalUpdate::Path(crate::units::location::PathEdit::Point(point))
        .apply_for(owner, goal, sim_world);
}

pub fn location_goal_set_point_in(world: &mut crate::World, goal: impl Into<Option<GoalId>>, point: [f32; 3]) {
    crate::units::location::PathEdit::Point(point).apply_in(world.goals_mut(), goal);
}

pub fn location_goal_point_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> Ge3DPoint {
    let l = crate::units::location::get_in(world, goal).location;
    Ge3DPoint { x: l[0], y: l[1], z: l[2] }
}

/// `NewLocationGoal(point, arg, forced, face, yaw, auto, state)` (EEUGRust.cpp): a location goal made by its
/// `GoalAction::NewLocation` (the flags in `i`, the point and yaw in `f`).
pub fn goal_new_location_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    arg: bool,
    record: EeUnitsLocationGoal,
    sim_world: &mut crate::World,
) -> GoalId {
    GoalSeed::Location(EeUnitsLocationGoal { group_movement: false, ..record })
        .allocate_for(owner, arg, sim_world)
        .expect("a location needs no targets")
}

pub fn goal_point_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    action: GoalAction,
    goal: impl Into<Option<GoalId>>,
    unit: Option<UnitHandle>,
    point: &mut [f32; 3],
    seed: bool,
    sim_world: &mut crate::World,
) {
    let mut io = EeUnitsGoalIo::default();
    if seed {
        io.f[..3].copy_from_slice(point);
    }
    crate::units::goal_obj::invoke_io_in(owner, goal, action, GoalArgs::Unit(unit), &mut io, sim_world);
    point.copy_from_slice(&io.f[..3]);
}

pub fn goal_explore_center_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    action: GoalAction,
    goal: impl Into<Option<GoalId>>,
    point: &mut [f32; 3],
    sim_world: &mut crate::World,
) {
    let mut io = EeUnitsGoalIo::default();
    crate::units::goal_obj::invoke_io_in(owner, goal, action, GoalArgs::None, &mut io, sim_world);
    point[0] = io.i[0] as i32 as f32 + 0.5;
    point[1] = io.i[1] as i32 as f32 + 0.5;
}

/// `EELocationGoalPoint(goal)`: a location goal's point, a heal goal's location, else 0, 0, 0.
#[cfg(test)]
pub fn ee_units_goal_location_point_any(goal: impl Into<Option<GoalId>>, sim_world: &crate::World) -> Ge3DPoint {
    let [x, y, z] = crate::units::location::movement(goal, sim_world).location;
    Ge3DPoint { x, y, z }
}

pub fn goal_location_point_any_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> Ge3DPoint {
    let [x, y, z] = crate::units::location::movement_in(world, goal).location;
    Ge3DPoint { x, y, z }
}

/// `EESetLocationGoalPoint(goal, point)`: a location goal's point, a heal goal's location (another goal untouched).
#[cfg(test)]
pub fn ee_units_goal_set_location_point_any(
    goal: impl Into<Option<GoalId>>,
    x: f32,
    y: f32,
    z: f32,
    sim_world: &mut crate::World,
) {
    crate::units::rust_goal::GoalUpdate::Path(crate::units::location::PathEdit::MovementPoint([x, y, z]))
        .apply(goal, sim_world);
}

pub fn goal_set_location_point_any_in(world: &mut crate::World, goal: impl Into<Option<GoalId>>, point: [f32; 3]) {
    crate::units::location::PathEdit::MovementPoint(point).apply_in(world.goals_mut(), goal);
}

/// `EELocationGoalYaw(goal)` in `world`: a location goal's yaw, else 0 (the heal goal's was made 0 and never changed).
pub fn goal_location_yaw_any_in(world: &crate::World, goal: impl Into<Option<GoalId>>) -> f32 {
    crate::units::location::movement_in(world, goal).yaw
}

/// The saved kind is a wire value. All of its default fields belong to the
/// same world as the base. Only a patrol needs a second arena entry.
pub(super) fn empty_goal(world: &mut crate::World, kind: EEUnitGoalKind) -> crate::world::GoalKind {
    use crate::units::{build, calamity, gather, load, patrol, patrol_group, unload};
    use crate::world::GoalKind;
    match kind {
        EEUnitGoalKind::kGoalAttackGround => {
            GoalKind::AttackGround(crate::combat::goal_objects::GroundGoal { target: [0; 3] })
        }
        EEUnitGoalKind::kGoalAttackUnit => GoalKind::AttackUnit(Default::default()),
        EEUnitGoalKind::kGoalBuildRepair => GoalKind::Build(build::Build::empty()),
        EEUnitGoalKind::kGoalCastCalamity => GoalKind::Calamity(calamity::EMPTY),
        EEUnitGoalKind::kGoalExplore => GoalKind::Explore(Default::default()),
        EEUnitGoalKind::kGoalGather => GoalKind::Gather(gather::Gather::empty()),
        EEUnitGoalKind::kGoalLoadTransport | EEUnitGoalKind::kGoalLoadGarrison => {
            GoalKind::Load(load::Load::empty(kind).into())
        }
        EEUnitGoalKind::kGoalLocation => GoalKind::Location(Default::default()),
        EEUnitGoalKind::kGoalPatrol => GoalKind::Patrol({
            let route = patrol_group::new_group_in(world.patrol_groups_mut());
            patrol::Patrol::empty(route)
        }),
        EEUnitGoalKind::kGoalUnloadTransport => GoalKind::Unload(unload::EMPTY),
        EEUnitGoalKind::kGoalHealUnit => GoalKind::Heal(Default::default()),
    }
}

/// A load record gives its provisional number back. The saved ID is read later.
pub fn goal_create_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    kind: EEUnitGoalKind,
    sim_world: &mut crate::World,
) -> GoalId {
    GoalSeed::Saved(kind).allocate_for(owner, false, sim_world).expect("an empty goal needs no targets")
}

/// `EEUnitGoal::IsActive(out)` (+0x0c; units round 12, was ee/EEUnitGoal.h's body): the gather goal reports
/// `kActionIdle` (5000) into `out` while not active; the answer is `is_active`.
pub fn is_active(goal: &crate::units::goal_obj::GoalBaseSnapshot, out: &mut u32) -> bool {
    if goal.kind == EEUnitGoalKind::kGoalGather && !goal.is_active {
        *out = 5000;
    }
    goal.is_active
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_targets_only_resolve_live_handles_in_the_supplied_world() {
        use crate::units::{gather::Gather, rust_goal::Held};
        use crate::world::GoalKind;
        let mut world = crate::World::new();
        let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
        for (resource, expected) in
            [(Held::Saved(27), None), (Held::Object(UnitHandle::fixture(27)), Some(UnitHandle::fixture(27)))]
        {
            world
                .goals_mut()
                .set_kind_state(goal, GoalKind::Gather(Gather { resource, waiting: true, ..Gather::empty() }));
            let facts = WorkerTarget::read(&world, goal);
            assert_eq!((facts.unit, facts.gather_waiting), (expected, Some(true)));
            assert!(!facts.is_build());
            assert!(!facts.site_taken(&world));
        }
        assert_eq!(WorkerTarget::read(&crate::World::new(), goal).gather_waiting, None);
        world.goals_mut().remove(goal);
        assert_eq!(WorkerTarget::read(&world, goal).unit, None);
    }

    #[test]
    fn loading_a_goal_preserves_the_next_id_across_wraparound() {
        let mut goals = crate::world::goal::Goals::new();
        goals.set_counter(u32::MAX);
        let loaded = goals.alloc(EEUnitGoalKind::kGoalPatrol, false, 0);
        let read = |goals: &crate::world::goal::Goals, goal| goals.get(goal).map(|g| (g.kind, g.id));
        assert_eq!(read(&goals, loaded), Some((EEUnitGoalKind::kGoalPatrol, 0)));
        goals.return_load_id(loaded);
        assert_eq!(read(&goals, loaded), Some((EEUnitGoalKind::kGoalPatrol, u32::MAX)));
        let next = goals.alloc(EEUnitGoalKind::kGoalLocation, true, 0);
        assert_eq!(read(&goals, next), Some((EEUnitGoalKind::kGoalLocation, 0)));
        goals.remove(loaded);
        assert_eq!(read(&goals, loaded), None);
    }

    #[test]
    fn registered_load_binds_the_live_carrier_and_sort_order_before_callbacks() {
        let mut world = crate::World::new();
        let mut insert = |id| {
            let mut record = Box::new(crate::world::Unit::new(true));
            record.rts.unit_id = id;
            let (_, handle) = world.units_mut().insert(record, true);
            world.unit_ids.register(id, handle);
            handle
        };
        let carrier = insert(40);
        let late = insert(99);
        let early = insert(3);
        let kind = EEUnitGoalKind::kGoalLoadTransport;
        world.goals_mut().enable_fixture_orders();
        let std::ops::ControlFlow::Continue(manifest) =
            LoadPhase::Registered(RegisteredLoad { kind, arg: true, carrier: 40, passengers: &[99, 88, 3, 99] })
                .prepare_in(&mut world)
        else {
            panic!("new manifest should yield to rendezvous")
        };
        let goal = manifest.goal;
        assert_eq!(world.goals().kind(goal), Some(kind));
        let holders = |w: &crate::World, u| w.units().holders(w.units().id_of_handle(u).unwrap());
        for unit in [carrier, early, late] {
            assert_eq!(holders(&world, unit), Some(2));
        }
        use super::super::load::{passengers_in, AddPassengers};
        assert_eq!(passengers_in(&world, goal), [early, late]);
        world.unit_ids.unregister(40, carrier);
        world.unit_ids.unregister(3, early);
        let pending = RegisteredLoad { kind, arg: false, carrier: 40, passengers: &[3] }.prepare_in(&mut world).goal;
        assert!(passengers_in(&world, pending).is_empty());
        assert_eq!(
            LoadPhase::Append(AddPassengers::Registered(goal, &[3, 99, 99])).prepare_in(&mut world).break_value(),
            Some(goal)
        );
        assert_eq!(passengers_in(&world, goal), [early, late]);
        assert_eq!(holders(&world, late), Some(2));
        AddPassengers::Handles(goal, &[carrier, early, carrier]).prepare_in(&mut world);
        assert_eq!(passengers_in(&world, goal), [early, late, carrier]);
        assert_eq!(holders(&world, carrier), Some(3));
        world.goals_mut().remove(goal);
        let retired = world.units().id_of_handle(carrier).unwrap();
        world.units_mut().remove(retired);
        let replacement = RegisteredLoad { kind, arg: false, carrier: 40, passengers: &[] }.prepare_in(&mut world).goal;
        assert_ne!(goal, replacement);
        assert_eq!(LoadPhase::Publish(manifest).prepare_in(&mut world).break_value(), Some(goal));
        AddPassengers::Handles(goal, &[late]).prepare_in(&mut world);
        assert!(passengers_in(&world, replacement).is_empty());
        assert_eq!(holders(&world, late), Some(2));
    }

    #[test]
    fn load_order_uses_only_the_supplied_arena() {
        let mut units = crate::world::unit::Units::new();
        let mut insert = |id| {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.rts.unit_id = id;
            units.insert(unit, false).1
        };
        let late = insert(99);
        let early = insert(3);
        let mut handles = [late, early, late, early].to_vec();
        sort_load_units_in(&units, &mut handles);
        assert_eq!(handles, [early, late]);
    }

    #[test]
    fn only_an_inactive_gather_goal_reports_idle() {
        let mut out = 7;
        let mut world = crate::World::new();
        let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
        let mut g = crate::units::goal_obj::goal_base(goal, &world).unwrap();
        g.is_active = false;
        assert!(!is_active(&g, &mut out));
        assert_eq!(out, 5000);
        out = 7;
        g.is_active = true;
        assert!(is_active(&g, &mut out));
        g.is_active = false;
        g.kind = EEUnitGoalKind::kGoalLocation;
        assert!(!is_active(&g, &mut out));
        assert_eq!(out, 7);
    }

    #[test]
    fn saved_goal_initializes_each_kind_without_consuming_an_id() {
        let sim_world = &mut crate::World::new();
        use crate::world::GoalKind;
        let mut world = crate::World::new();
        world.goals_mut().enable_fixture_orders();
        world.goals_mut().set_counter(29);
        for number in 0..=255 {
            // A number that names no kind makes no goal: goals.rs `load` fails there.
            let Some(kind) = EEUnitGoalKind::from_id(number) else { continue };
            let handle = GoalSeed::Saved(kind).insert_in(&mut world, false).unwrap();
            let record = world.goals().get(handle).unwrap();
            assert_eq!(record.kind, kind);
            assert_eq!(record.id, 29);
            assert_eq!(world.goals().counter(), 29);
            assert!(matches!(
                (number, &record.state),
                (1, GoalKind::Location(_))
                    | (2, GoalKind::AttackUnit(_))
                    | (3, GoalKind::AttackGround(_))
                    | (4, GoalKind::Build(_))
                    | (6, GoalKind::Gather(_))
                    | (7 | 12, GoalKind::Load(_))
                    | (8, GoalKind::Unload(_))
                    | (9, GoalKind::Patrol(_))
                    | (10, GoalKind::Explore(_))
                    | (11, GoalKind::Calamity(_))
                    | (15, GoalKind::Heal(_))
            ));
        }
        assert_eq!(world.goals().len(), 12);
        assert_eq!(world.goals().counter(), 29);
    }

    #[test]
    fn the_location_setters_change_one_field() {
        let g = GoalId::fixture(0x9a10);
        crate::world::game_hooks::with_world_mut(|sim_world| {
            crate::units::location::put(
                g,
                EeUnitsLocationGoal { location: [1.0, 2.0, 3.0], yaw: 0.5, forced_move: true, ..Default::default() },
                sim_world,
            )
        });
        crate::world::game_hooks::with_world_mut(|sim_world| {
            set_group_movement_for(crate::units::rust_goal::TEST_GOAL_OWNER, g, true, sim_world)
        });
        crate::world::game_hooks::with_world_mut(|sim_world| {
            crate::units::rust_goal::GoalUpdate::Path(crate::units::location::PathEdit::GroupState(7))
                .apply(g, sim_world)
        });
        crate::world::game_hooks::with_world_mut(|sim_world| {
            location_goal_set_point_for(crate::units::rust_goal::TEST_GOAL_OWNER, g, [4.0, 5.0, 6.0], sim_world)
        });
        let r = crate::units::rust_goal::TEST_GOAL_OWNER.inspect(|w| location_goal_of_in(w, g));
        assert_eq!(r.location, [4.0, 5.0, 6.0]);
        assert_eq!((r.yaw, r.forced_move, r.group_movement, r.group_path_state), (0.5, true, true, 7));
        crate::world::game_hooks::with_world_mut(|sim_world| {
            set_group_movement_for(crate::units::rust_goal::TEST_GOAL_OWNER, g, false, sim_world)
        });
        assert!(!crate::units::rust_goal::TEST_GOAL_OWNER.inspect(|w| location_goal_of_in(w, g)).group_movement);
    }

    #[test]
    fn movement_point_preserves_heal_target_and_float_bits() {
        use crate::combat::goal_heal::{heal_of_for, EeCombatHealGoal};
        let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
        let id = owner.update(|w| crate::units::goal_obj::goal_new_in(w, EEUnitGoalKind::kGoalHealUnit, true, 0));
        owner.update(|w| {
            w.goals_mut().set_kind_state(
                id,
                crate::world::GoalKind::Heal(EeCombatHealGoal {
                    target: Some(UnitHandle::fixture(17)),
                    elapsed: 8,
                    ..Default::default()
                }),
            )
        });
        let nan = f32::from_bits(0x7fc00123);
        owner.update(|w| goal_set_location_point_any_in(w, id, [-0.0, nan, 2.25]));
        let p = owner.inspect(|w| goal_location_point_any_in(w, id));
        assert_eq!([p.x, p.y, p.z].map(f32::to_bits), [-0.0, nan, 2.25].map(f32::to_bits));
        assert_eq!(owner.inspect(|w| goal_location_yaw_any_in(w, id)), 0.0);
        let state = owner.update(|sim_world| heal_of_for(owner, Some(id), sim_world));
        assert_eq!((state.target, state.elapsed), (Some(UnitHandle::fixture(17)), 8));
    }

    #[test]
    fn only_a_garrison_marker_tracks_its_container() {
        let mut world = crate::World::new();
        world.goals_mut().enable_fixture_orders();
        let (unit, container) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        for (kind, expected) in
            [(EEUnitGoalKind::kGoalLoadGarrison, Some(unit)), (EEUnitGoalKind::kGoalLoadTransport, None)]
        {
            let manifest = LoadOrder { kind, arg: false, container: Some(container), handles: &mut Vec::new() }
                .prepare_in(&mut world);
            let holders = world.units().holders(unit);
            assert_eq!(visual_target_in(&world, manifest.goal), expected);
            assert_eq!(world.units().holders(unit), holders);
        }
    }

    #[test]
    fn visual_attack_target_follows_the_live_unit_without_taking_a_holder() {
        use crate::combat::goal_attack::EeCombatAttackGoal;
        let mut world = crate::World::new();
        let (unit, target) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
        world.goals_mut().set_kind_state(
            goal,
            crate::world::GoalKind::AttackUnit(EeCombatAttackGoal { target: Some(target), ..Default::default() }),
        );
        let holders = world.units().holders(unit);
        assert_eq!(visual_target_in(&world, goal), Some(unit));
        assert_eq!(world.units().holders(unit), holders);
        let removed = world.units_mut().remove(unit).unwrap();
        assert_eq!(visual_target_in(&world, goal), None);
        drop(removed);
    }

    #[test]
    fn the_location_point_of_any_goal_reads_its_kind() {
        let mut world = crate::World::new();
        let g = crate::units::goal_obj::goal_new_in(&mut world, EEUnitGoalKind::kGoalLocation, false, 0);
        crate::units::location::PathEdit::Location(EeUnitsLocationGoal { yaw: 0.25, ..Default::default() })
            .apply_in(world.goals_mut(), g);
        goal_set_location_point_any_in(&mut world, g, [1.0, 2.0, 3.0]);
        assert_eq!(goal_location_point_any_in(&world, g), Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 });
        assert_eq!(goal_location_yaw_any_in(&world, g), 0.25);
        assert_eq!(goal_location_point_any_in(&world, None), Ge3DPoint::default());
        assert_eq!(goal_location_yaw_any_in(&world, None), 0.0);
        let other = crate::units::goal_obj::goal_new_in(&mut world, EEUnitGoalKind::kGoalPatrol, false, 0);
        goal_set_location_point_any_in(&mut world, other, [7.0, 7.0, 7.0]);
        assert_eq!(goal_location_point_any_in(&world, other), Ge3DPoint::default());
    }

    #[test]
    fn the_blocks_carry_three_integers() {
        let io = io3([4, -5, 6]);
        assert_eq!(&io.i[..4], &[4, -5, 6, 0]);
        assert_eq!(io.f, [0.0; 8]);
    }
}
