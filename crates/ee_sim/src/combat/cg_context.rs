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

/// `object` read through the world views (a live unit the query was handed).
fn unit<R>(owner: &dyn GameWorld, object: u64, f: impl FnOnce(&crate::World, &UnitView<'_>) -> Option<R>) -> Option<R> {
    owner.inspect(|w| f(w, &UnitView::from_world_handle(w, object)?))
}

pub(crate) fn side_part_for(owner: &dyn GameWorld, object: u64) -> Option<bool> {
    owner.inspect(|w| {
        let u = UnitView::from_world_handle(w, object)?;
        let g = u.complex_unit_in(w)?;
        let (next, previous) = (g.next_part_id(), g.previous_part_id());
        let after_next = next.and_then(|nid| UnitView::from_world_id(w, nid)?.next_part_id());
        let middle = next.is_some() && after_next.is_none() && previous.is_some();
        Some((next.is_none() && previous.is_some()) || middle)
    })
}

pub(crate) fn moves_freely_for(owner: &dyn GameWorld, object: u64) -> Option<bool> {
    owner.inspect(|w| {
        let u = w.units().get_by_handle(object)?;
        let b = crate::world::unit_fields::behavior_fields(w, u.complex.mBehavior)?;
        let melee = w.class(u.unit.mUnitClass?)?.fields.mIsMelee;
        Some(b.mCanMoveFreely || (melee && b.mMeleeCanMoveFreely) || (!melee && b.mRangedCanMoveFreely))
    })
}

/// `EERuleFloat(n)` (ee/EERulesWorld.h): a constant, or the world table's value it names.
fn rule_float(n: &ee_data::rules::RuleNumber) -> f32 {
    if n.world_row < 0 {
        return n.float;
    }
    let e = ee_data::tables::ee_data_world_entry(n.world_row as u32);
    match n.world_value {
        0 => e.mFloatValue,
        1 => e.mFloatValue2,
        2 => e.mLongValue as u32 as f32,
        _ => e.mLongValue2 as f32,
    }
}

pub(super) fn damage_inputs(
    owner: &dyn GameWorld,
    source: u64,
    target: u64,
    factors: Option<(i32, i32)>,
    i: &mut crate::combat::EeCombatDamageIn,
) {
    if let Some((ammo, weapon)) = factors {
        i.attack_factor = crate::combat::captured::attack_factor_for(owner, source, target, Some(ammo));
        let column = unit(owner, target, |w, u| u.class_in(w).map(|k| k.unit_class().fields.mWeapon)).unwrap_or(0);
        i.weapon_factor = ee_data::tables::weapon_to_hit_factor(column as usize, weapon as usize);
    }
    let rules = &crate::tech::civ::rules().combat;
    i.minimum_damage = rules.minimum_damage as i32;
    i.fanatic_factor = rule_float(&rules.fanatic_factor);
    i.elevation_step = rules.elevation_step;
    i.ally_factor = rules.ally_factor;
    i.herd_ally_factor = rules.herd_ally_factor;
    i.trample_damage = rules.trample_damage as i32;
    i.trample_threshold = rules.trample_threshold;
}

pub(super) fn notify_damage(owner: &dyn GameWorld, victim: u64) {
    let roll = owner
        .inspect(|world| crate::units::cls_status::DamageRoll::prepare(world, world.units().get_by_handle(victim)?));
    if let Some(roll) = roll {
        roll.apply_for(owner);
    }
}

pub(super) fn goal_location(owner: &dyn GameWorld, object: u64) -> ee_base::math::types::Ge3DPoint {
    let goal = unit(owner, object, |_, u| Some(u.active_goal_handle())).unwrap_or(0);
    let mut p = [0.; 3];
    crate::units::goal_calls::goal_point_in(owner, GoalAction::Location, goal, 0, &mut p, true);
    ee_base::math::types::Ge3DPoint::new(p[0], p[1], p[2])
}

pub(super) fn retaliate(owner: &dyn GameWorld, object: u64, target: u64, location: bool) -> u64 {
    let goal = if location {
        let [x, y, _] = unit(owner, target, |w, u| Some(u.location_in(w))).unwrap_or_default();
        crate::units::goal_calls::goal_new_location_in(
            owner,
            false,
            crate::units::location::EeUnitsLocationGoal { location: [x, y, 0.], ..Default::default() },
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
    if unit(owner, helper, |world, u| {
        Some(crate::units::script::class_action(world, u.class_in(world)?.unit_class(), action))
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
    if let Some(class) = unit(owner, helper, |w, u| Some(u.class_in(w)?.handle())) {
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
