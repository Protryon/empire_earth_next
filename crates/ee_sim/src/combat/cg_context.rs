//! Each nested combat query keeps its own context. Temporary geometry and footprint
//! data belong to the operation that consumes them.
#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::rust_goal::GoalAction;
use std::cell::RefCell;

use crate::combat::cg_query::QueryContext;
use crate::combat::reads::*;
use crate::combat::world::*;

use crate::world::game_hooks::GameWorld;
use crate::world::view::UnitView;

use crate::units::rec;

pub(crate) fn side_part_for(owner: &dyn GameWorld, object: u64) -> Option<bool> {
    rec::with_world_unit_in(owner, object, |w, id, _| side_part_in(w, &UnitView::from_world_id(w, id)?))?
}

pub(crate) use crate::combat::reads::side_part_in;

pub(crate) fn moves_freely_for(owner: &dyn GameWorld, object: u64) -> Option<bool> {
    rec::with_world_unit_in(owner, object, |w, _, u| super::retaliation::Behavior::read(w, u).map(|b| b.moves_freely))?
}

pub(super) fn goal_location(owner: &dyn GameWorld, goal: u64) -> ee_base::math::types::Ge3DPoint {
    let mut p = [0.; 3];
    crate::units::goal_calls::goal_point_in(owner, GoalAction::Location, goal, 0, &mut p, true);
    ee_base::math::types::Ge3DPoint::new(p[0], p[1], p[2])
}

pub(super) fn retaliate(owner: &dyn GameWorld, object: u64, target: u64, location: Option<[f32; 3]>) -> u64 {
    let goal = if let Some(location) = location {
        crate::units::goal_calls::goal_new_location_in(
            owner,
            false,
            crate::units::location::EeUnitsLocationGoal { location, ..Default::default() },
        )
    } else {
        crate::units::goal_calls::attack_in(owner, false, object, target, false)
    };
    crate::units::goals::unit_set_goal_in(owner, object, crate::units::goals::QueueEntry { index: 0, goal }, true);
    goal
}
pub(super) fn assist(owner: &dyn GameWorld, helper: u64, goal: u64) {
    let clone = crate::units::goal_obj::clone_goal_in(owner, goal);
    // GetStartAction only queries the cloned goal. Resolve it outside the
    // helper's borrow, then check the script and class together.
    let action = start_action(owner, clone);
    if rec::with_unit_and_class_in(owner, helper, |world, _, class| {
        class.map_or(0, |class| crate::units::script::class_action(world, class, action))
    })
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
    );
    crate::units::cu_body::start_action(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        helper,
        start_action(owner, clone) as i64,
    );
    // The goal or action may have changed the helper's class.
    if let Some(class) = rec::with_unit_class_in(owner, helper, |_, class| class.as_handle()) {
        crate::units::uck_kinds::game::action_for_owner(owner, class, helper);
    }
}

/// `mHelpGoal->GetStartAction()`
fn start_action(owner: &dyn GameWorld, help_goal: u64) -> i32 {
    let what = GoalAction::StartAction;
    crate::units::goal_obj::invoke_in(owner, help_goal, what, (0, 0)) as i32
}

/// `body` over a new context and host of `unit`, `goal` and `class` (the call's).
pub(super) fn with_context_for<R>(
    owner: &dyn GameWorld,
    (unit, goal): (u64, u64),
    class: u64,
    body: impl FnOnce(&mut EeCombatWorldHost<'_>) -> R,
) -> R {
    let c = RefCell::new(QueryContext { unit, goal });
    let query = EeCombatQueryHost { owner, ctx: Some(&c) };
    body(&mut EeCombatWorldHost { query, class })
}

pub(crate) fn with_stored_query_for<R>(
    owner: &dyn GameWorld,
    unit: u64,
    class: u64,
    body: impl FnOnce(&mut Stored<'_, EeCombatWorldHost<'_>>) -> R,
) -> R {
    with_context_for(owner, (unit, 0), class, |host| body(&mut Stored::new(host)))
}
