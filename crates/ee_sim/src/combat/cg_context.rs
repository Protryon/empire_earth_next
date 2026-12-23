//! Each nested combat query keeps its own context. Temporary geometry and footprint
//! data belong to the operation that consumes them.
#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{GoalId, UnitClassHandle, UnitHandle};
use crate::units::rust_goal::GoalAction;
use std::cell::RefCell;

use crate::combat::cg_query::QueryContext;
use crate::combat::reads::*;
use crate::combat::world::*;

use crate::world::game_hooks::GameWorld;

use crate::units::rec;

pub(super) fn goal_location(
    owner: &dyn GameWorld,
    goal: Option<GoalId>,
    sim_world: &mut crate::World,
) -> ee_base::math::types::Ge3DPoint {
    let mut p = [0.; 3];
    crate::units::goal_calls::goal_point_in(owner, GoalAction::Location, goal, None, &mut p, true, sim_world);
    ee_base::math::types::Ge3DPoint::new(p[0], p[1], p[2])
}

pub(super) fn assist(
    owner: &dyn GameWorld,
    helper: Option<UnitHandle>,
    goal: Option<GoalId>,
    sim_world: &mut crate::World,
) {
    let clone = crate::units::goal_obj::clone_goal_in(owner, goal, sim_world);
    // GetStartAction only queries the cloned goal. Resolve it outside the
    // helper's borrow, then check the script and class together.
    let action = start_action(owner, clone, sim_world);
    if rec::with_unit_and_class_in(
        owner,
        helper,
        |world, _, class| class.map_or(0, |class| crate::units::script::class_action(world, class, action)),
        sim_world,
    )
    .unwrap_or(0)
        == 0
    {
        return;
    }
    crate::units::goals::unit_set_goal_in(
        owner,
        helper,
        crate::units::goals::QueueEntry { index: 0, goal: clone },
        true,
        sim_world,
    );
    crate::units::cu_body::start_action(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        helper,
        start_action(owner, clone, sim_world) as i64,
        sim_world,
    );
    // The goal or action may have changed the helper's class.
    crate::units::uck_kinds::game::current_action(owner, UnitHandle::opt_u64(helper), true, sim_world);
}

/// `mHelpGoal->GetStartAction()`
fn start_action(owner: &dyn GameWorld, help_goal: Option<GoalId>, sim_world: &mut crate::World) -> i32 {
    let what = GoalAction::StartAction;
    crate::units::goal_obj::invoke_in(owner, help_goal, what, crate::units::rust_goal::GoalArgs::None, sim_world) as i32
}

/// `body` over a new context and host of `unit`, `goal` and `class` (the call's).
pub(super) fn with_context_for<R>(
    owner: &dyn GameWorld,
    (unit, goal): (Option<UnitHandle>, Option<GoalId>),
    class: Option<UnitClassHandle>,
    body: impl FnOnce(&mut EeCombatWorldHost<'_>) -> R,
) -> R {
    let c = RefCell::new(QueryContext { unit, goal });
    let query = EeCombatQueryHost { owner, ctx: Some(&c) };
    body(&mut EeCombatWorldHost { query, class })
}

pub(crate) fn with_stored_query_for<R>(
    owner: &dyn GameWorld,
    unit: Option<UnitHandle>,
    class: Option<UnitClassHandle>,
    body: impl FnOnce(&mut Stored<'_, EeCombatWorldHost<'_>>) -> R,
) -> R {
    with_context_for(owner, (unit, None), class, |host| body(&mut Stored::new(host)))
}
