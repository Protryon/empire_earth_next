//! The unit host's goal constructions (`ee_units_host_goal_new`, EEUnitHost.cpp until the units' round 4): a group
//! command's `EeGoalSpec` made into a goal object here, with the same `EEUGRust::New*` operations the C++ called
//! (each a [`new_goal_in`] and one body call), and the goal's release (`delete`: the kind's destroy, the object).
//!
//! [`plan`] is the pure part: what a spec makes (the kind, the argument, the body operation and its handles and
//! block), the units resolved by id; [`make_in`] carries a plan out.

use crate::ids::TechnologyId;
use crate::ids::{GoalId, PatrolGroupId, PlayerHandle, UnitHandle};
use crate::unit_ids::EEUnitCategory;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::rust_goal::{GoalAction, GoalArgs};

use crate::units::goal_obj::{GoalMutation, GoalSeed};
use crate::units::host::EeGoalSpec;
use crate::units::host::EE_UNIT_ID_NONE;
use crate::units::rust_goal::EeUnitsGoalIo;

/// What a spec makes: `EEUnitGoal::Make(kind, arg)`, then the body `op` with `a`, `b` and the block (`i`, `f`); a
/// location goal's group movement set afterwards (`SetUseGroupMovement`) when given.
#[derive(Debug, Clone, PartialEq)]
pub struct GoalPlan {
    pub kind: EEUnitGoalKind,
    pub arg: bool,
    pub op: GoalAction,
    pub args: GoalArgs,
    pub i: [i64; 4],
    pub f: [f32; 4],
    pub group_movement: Option<bool>,
}

/// An allocated goal with an optional constructor awaiting its callbacks.
pub(crate) type PendingGoal = (GoalId, Option<Constructor>);

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Constructor {
    Plan(GoalPlan),
    Unload(super::unload::Unload),
}

impl GoalPlan {
    pub(crate) fn attack(arg: bool, attacker: Option<UnitHandle>, target: Option<UnitHandle>, convert: bool) -> Self {
        Self::new(
            EEUnitGoalKind::kGoalAttackUnit,
            arg,
            GoalAction::NewAttack { convert },
            GoalArgs::Units(attacker, target),
        )
    }

    pub(crate) fn patrol_route(arg: bool, group: Option<PatrolGroupId>, point: Option<UnitHandle>) -> Self {
        Self::new(EEUnitGoalKind::kGoalPatrol, arg, GoalAction::NewPatrol, GoalArgs::Route { group, point })
    }

    /// The caller has resolved both handles. Allocate before leaving their
    /// generation, but leave callbacks to the owner after releasing the borrow.
    pub(crate) fn stage(&self, world: &mut crate::World) -> PendingGoal {
        Order::Plan(self).prepare_in(world).expect("a resolved plan has no missing inputs")
    }

    fn new(kind: EEUnitGoalKind, arg: bool, op: GoalAction, args: GoalArgs) -> Self {
        GoalPlan { kind, arg, op, args, i: [0; 4], f: [0.0; 4], group_movement: None }
    }
}

/// The location goal's block (`NewLocationGoal`: forced move, facing, auto waypoint, group path state; the point
/// and the yaw).
fn location(arg: bool, forced: bool, face: bool, point: [f32; 3], yaw: f32) -> GoalPlan {
    let mut p = GoalPlan::new(EEUnitGoalKind::kGoalLocation, arg, GoalAction::NewLocation, GoalArgs::None);
    p.i = [i64::from(forced), i64::from(face), 0, 0];
    p.f = [point[0], point[1], point[2], yaw];
    p
}

/// The plan of `spec` (None: the C++ returned NULL, a required unit is gone).
/// `unit(id)` is the unit's object (0 for none), `complex_of(object)` its `complex_unit`, `player_of(object)` its
/// `player`.
pub fn plan(
    spec: &EeGoalSpec,
    unit: &dyn Fn(u32) -> Option<UnitHandle>,
    complex_of: &dyn Fn(UnitHandle) -> Option<UnitHandle>,
    player_of: &dyn Fn(UnitHandle) -> Option<PlayerHandle>,
) -> Option<GoalPlan> {
    use EeGoalSpec::*;
    Some(match *spec {
        Explore { b1c } => GoalPlan::new(EEUnitGoalKind::kGoalExplore, b1c, GoalAction::NewExplore, GoalArgs::None),
        AttackGround { point, b1c } => {
            let mut p = GoalPlan::new(EEUnitGoalKind::kGoalAttackGround, b1c, GoalAction::NewGround, GoalArgs::None);
            p.f[..3].copy_from_slice(&point);
            p
        }
        AttackUnit { attacker, target, b1c, convert } => {
            GoalPlan::attack(b1c, unit(attacker), Some(unit(target)?), convert)
        }
        Gather { resource, dropoff, b1c } => GoalPlan::new(
            EEUnitGoalKind::kGoalGather,
            b1c,
            GoalAction::NewGather,
            GoalArgs::Units(unit(resource), unit(dropoff)),
        ),
        Heal { target, b1c } => {
            GoalPlan::new(EEUnitGoalKind::kGoalHealUnit, b1c, GoalAction::NewHeal, GoalArgs::Unit(Some(unit(target)?)))
        }
        Patrol { b1c } => GoalPlan::new(EEUnitGoalKind::kGoalPatrol, b1c, GoalAction::PatrolNewEmpty, GoalArgs::None),
        PatrolRoute { route, target, b1c } => GoalPlan::patrol_route(b1c, route, unit(target)),
        Location { point, forced, rotating, facing, group_movement } => {
            let mut p = location(true, forced, rotating, point, facing);
            p.group_movement = Some(group_movement);
            p
        }
        Unload { first, tile, b1c } => {
            let mut p = GoalPlan::new(
                EEUnitGoalKind::kGoalUnloadTransport,
                b1c,
                GoalAction::NewUnload,
                GoalArgs::Unit(complex_of(unit(first)?)),
            );
            p.i[..2].copy_from_slice(&tile.map(|v| i64::from(v as i32)));
            p
        }
        Move { point: [x, y], b1c } => location(b1c, true, false, [x, y, 0.], 0.),
        Build { target, b1c } => {
            let target = unit(target)?;
            let site = GoalArgs::Site { player: player_of(target), building: Some(target) };
            GoalPlan::new(EEUnitGoalKind::kGoalBuildRepair, b1c, GoalAction::NewBuild, site)
        }
        Cast { caster, target, tile: [x, y], technology, b1c } => {
            let mut p = GoalPlan::new(
                EEUnitGoalKind::kGoalCastCalamity,
                b1c,
                GoalAction::NewCalamity,
                GoalArgs::Units(Some(unit(caster)?), unit(target)),
            );
            p.i[..3].copy_from_slice(&[x, y, technology.raw()].map(i64::from));
            p
        }
    })
}

/// Resolve the complete plan under the caller's borrow. Looking the unit up
/// through the host here would re-enter the world for each goal argument.
fn plan_in(w: &crate::World, spec: &EeGoalSpec) -> Option<GoalPlan> {
    let units = w.units();
    let unit = |id| w.unit_ids.resolve(id, crate::units::ffi::UnitLookup::Live);
    let complex_of = |u: UnitHandle| units.get_by_handle(u).and_then(|unit| units.key_of(unit.unit.complex_unit?));
    let player_of = |u: UnitHandle| units.get_by_handle(u).and_then(|unit| w.player_key(unit.rts.player?));
    plan(spec, &unit, &complex_of, &player_of)
}

/// Seed self-contained orders in the allocation borrow. Orders acquiring
/// external references must keep their original constructor and callback order.
fn prepare(plan: GoalPlan) -> (GoalSeed, bool, Option<GoalPlan>) {
    let deferred = |p: GoalPlan| (GoalSeed::Bare(p.kind), p.arg, Some(p));
    let [x, y, z, yaw] = plan.f;
    let seed = match (plan.kind, plan.op, plan.group_movement) {
        (EEUnitGoalKind::kGoalLocation, GoalAction::NewLocation, movement) => {
            GoalSeed::Location(crate::units::location::EeUnitsLocationGoal {
                location: [x, y, z],
                yaw,
                forced_move: plan.i[0] != 0,
                should_face: plan.i[1] != 0,
                auto_waypoint: plan.i[2] != 0,
                group_movement: movement.unwrap_or(false),
                group_path_state: plan.i[3] as u8,
            })
        }
        (EEUnitGoalKind::kGoalAttackUnit, GoalAction::NewAttack { convert }, None) => {
            let (attacker, target) = plan.args.units();
            GoalSeed::Attack { attacker, target, convert }
        }
        (EEUnitGoalKind::kGoalBuildRepair, GoalAction::NewBuild, None) => {
            let (player, target) = plan.args.site();
            GoalSeed::Build { player, target }
        }
        (EEUnitGoalKind::kGoalCastCalamity, GoalAction::NewCalamity, None) => {
            let (source, target) = plan.args.units();
            let tile = [plan.i[0] as i32, plan.i[1] as i32];
            GoalSeed::Cast(super::calamity::Cast::new(source, target, tile, TechnologyId::new(plan.i[2] as i32)))
        }
        (EEUnitGoalKind::kGoalHealUnit, GoalAction::NewHeal, None) => GoalSeed::Heal(plan.args.unit()),
        (EEUnitGoalKind::kGoalGather, GoalAction::NewGather, None) => {
            let (resource, storage) = plan.args.units();
            GoalSeed::Gather { resource, storage }
        }
        (EEUnitGoalKind::kGoalAttackGround, GoalAction::NewGround, None) => GoalSeed::Ground([x, y, z]),
        (EEUnitGoalKind::kGoalPatrol, GoalAction::PatrolNewEmpty, None) => GoalSeed::Patrol,
        (EEUnitGoalKind::kGoalPatrol, GoalAction::NewPatrol, None) => {
            let (group, target) = plan.args.route();
            GoalSeed::PatrolRoute { group, target }
        }
        (EEUnitGoalKind::kGoalExplore, GoalAction::NewExplore, None) => GoalSeed::Explore,
        _ => return deferred(plan),
    };
    (seed, plan.arg, None)
}

/// Keep the address unresolved until the goal can retain the corresponding
/// unit. Heal specs require a patient. Direct heal orders allow an empty target.
pub(super) enum Construction<'a, U> {
    Spec(&'a EeGoalSpec),
    Plan(&'a GoalPlan),
    Seed(GoalSeed, bool),
    Heal { patient: U, arg: bool },
    Unload(super::goal_obj::UnloadOrder<U>),
}

pub(super) type Order<'a> = Construction<'a, Option<UnitHandle>>;

impl<U: super::unit_queries::UnitAddress> GoalMutation for Construction<'_, U> {
    type Pending = Option<PendingGoal>;

    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        use super::goal_obj::UnloadOrder;
        let plan = match self {
            Self::Spec(spec) => plan_in(world, spec)?,
            Self::Plan(plan) => plan.clone(),
            Self::Seed(seed, arg) => return insert_seed(world, (seed, arg, None)),
            Self::Heal { patient, arg } => {
                let seed = GoalSeed::Heal(patient.handle(world));
                return insert_seed(world, (seed, arg, None));
            }
            Self::Unload(order) => return Some(prepare_unload(world, order)),
        };
        #[cfg(test)]
        if !world.goals().executes_orders() {
            return insert_seed(world, (GoalSeed::Bare(plan.kind), plan.arg, Some(plan)));
        }
        if matches!(
            (plan.kind, plan.op, plan.group_movement),
            (EEUnitGoalKind::kGoalUnloadTransport, GoalAction::NewUnload, None)
        ) {
            return Some(prepare_unload(
                world,
                UnloadOrder { transport: plan.args.unit(), arg: plan.arg, tile: [plan.i[0] as i32, plan.i[1] as i32] },
            ));
        }
        insert_seed(world, prepare(plan))
    }
}

fn insert_seed(
    world: &mut crate::World,
    (seed, arg, deferred): (GoalSeed, bool, Option<GoalPlan>),
) -> Option<PendingGoal> {
    Some((seed.insert_in(world, arg)?, deferred.map(Constructor::Plan)))
}

fn prepare_unload(
    world: &mut crate::World,
    order: super::goal_obj::UnloadOrder<impl super::unit_queries::UnitAddress>,
) -> PendingGoal {
    let (goal, pending) = order.prepare_in(world);
    (goal, pending.map(Constructor::Unload))
}

pub(super) fn make_from(
    owner: &dyn crate::world::game_hooks::GameWorld,
    order: Construction<'_, impl super::unit_queries::UnitAddress>,
    sim_world: &mut crate::World,
) -> Option<GoalId> {
    Some(finish(owner, order.commit_for(owner, sim_world)?, sim_world))
}

/// Constructors can release references and re-enter the world.
pub(crate) fn finish(
    owner: &dyn crate::world::game_hooks::GameWorld,
    (goal, deferred): PendingGoal,
    sim_world: &mut crate::World,
) -> GoalId {
    match deferred {
        Some(Constructor::Plan(body)) => initialize(owner, goal, &body, sim_world),
        Some(Constructor::Unload(search)) => search.finish_placement(owner, goal, sim_world),
        None => {}
    }
    goal
}

/// Resolve all handles and allocate before any constructor can re-enter the World.
#[cfg(test)]
pub fn new_goal(spec: &EeGoalSpec, sim_world: &mut crate::World) -> Option<GoalId> {
    make_from(crate::units::rust_goal::TEST_GOAL_OWNER, Order::Spec(spec), sim_world)
}

/// Resolve all handles in `owner` and allocate before any constructor can re-enter the World.
pub fn new_goal_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    spec: &EeGoalSpec,
    sim_world: &mut crate::World,
) -> Option<GoalId> {
    make_from(owner, Order::Spec(spec), sim_world)
}

/// `goal->Clone()` in `owner`: the kind's clone with the goal's own argument.
pub fn clone_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    sim_world: &mut crate::World,
) -> Option<GoalId> {
    crate::units::goal_obj::clone_goal_in(owner, goal, sim_world)
}

/// The cargo test follows the saved ID index and its store fallback.
pub(super) fn can_unload_in(world: &crate::World, unit: u32) -> bool {
    if unit == EE_UNIT_ID_NONE {
        return false;
    }
    let key = crate::world::unit::UnitKey::SavedOrLegacy(crate::ids::SavedUnitId::new(unit));
    let Some((_, source)) = key.resolve(world) else {
        return false;
    };
    let carries = source.unit.unit_class.and_then(|id| world.class(id)).is_some_and(|c| {
        matches!(
            c.fields.category,
            EEUnitCategory::kUnitCategoryLandTransport
                | EEUnitCategory::kUnitCategoryHelicopterTransport
                | EEUnitCategory::kUnitCategoryNavalTransport
                | EEUnitCategory::kUnitCategorySpaceTransport
                | EEUnitCategory::kUnitCategoryFortress
        ) || c.fields.is_paratrooper_bomber
    });
    carries
        && source.unit.complex_unit.and_then(|id| world.units().get(id)).is_some_and(|u| !u.complex.cargo.is_empty())
}

/// SetTransport follows the live registry, which may still refer to an
/// older generation during reload. Invoke only after releasing the arena.
pub(super) fn transport_assignment(
    world: &crate::World,
    goal: impl Into<Option<GoalId>>,
    unit: u32,
) -> (crate::units::goal_obj::GoalCall, Option<UnitHandle>) {
    let goal = goal.into();
    let units = world.units();
    let complex = crate::units::ffi::resolve_unit_in(world, unit).and_then(|u| units.key_of(u.unit.complex_unit?));
    let call =
        crate::units::goal_obj::GoalCall::from_record(goal, GoalAction::UnloadSetTransport, world.goals().get(goal));
    (call, complex)
}

/// The unload goal's `CanUnloadAtDestination()` in `owner`.
pub fn can_unload_goal_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: impl Into<Option<GoalId>>,
    sim_world: &mut crate::World,
) -> bool {
    crate::units::goal_obj::invoke_in(owner, goal, GoalAction::UnloadCanUnload, GoalArgs::None, sim_world) != 0
}

/// Carries out a plan in `owner`.
pub fn make_in(owner: &dyn crate::world::game_hooks::GameWorld, p: &GoalPlan, sim_world: &mut crate::World) -> GoalId {
    make_from(owner, Order::Plan(p), sim_world).expect("a resolved plan has no missing inputs")
}

fn initialize(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: GoalId,
    p: &GoalPlan,
    sim_world: &mut crate::World,
) {
    let mut io = EeUnitsGoalIo::default();
    io.i[..4].copy_from_slice(&p.i);
    io.f[..4].copy_from_slice(&p.f);
    crate::units::goal_obj::initialize_for_owner(owner, goal, p.kind, p.op, p.args, &mut io, sim_world);
    if let Some(g) = p.group_movement {
        crate::units::goal_calls::set_group_movement_for(owner, goal, g, sim_world);
    }
}

#[cfg(test)]
#[path = "goal_spec_tests.rs"]
mod tests;
