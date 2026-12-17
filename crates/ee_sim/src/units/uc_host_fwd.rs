//! Unit class statements use simulation-owned records and the live camera snapshot.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]
// a constant not in scope would be a binding pattern: refuse it
#![deny(unreachable_patterns, non_snake_case)]

use crate::combat::captured::FormulaTrace;
use crate::unit_ids::EEUnitGoalKind as K;

pub(super) fn erupt_at(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, position: [f32; 3]) {
    let goal = crate::units::goal_calls::attack_ground_in(owner, false, position);
    crate::units::goals::unit_set_goal_in(owner, unit, crate::units::goals::QueueEntry { index: 0, goal }, false);
}

/// `EEUGRust::NewUnloadTransport(transport, x, y, false)`
pub(super) fn new_unload(owner: &dyn crate::world::game_hooks::GameWorld, transport: u64, [x, y]: [i32; 2]) -> u64 {
    crate::units::goal_spec::make_in(
        owner,
        &crate::units::goal_spec::GoalPlan {
            kind: K::kGoalUnloadTransport as u8,
            arg: false,
            op: crate::units::rust_goal::GoalAction::NewUnload,
            a: transport,
            b: 0,
            i: [i64::from(x), i64::from(y), 0, 0],
            f: [0.0; 4],
            group_movement: None,
        },
    )
}

/// Resolve the robotic farm upgrade in the session that owns the placement.
pub(super) fn farm_type_in(world: &crate::World, player: u64) -> u32 {
    let robotic = crate::tech_tree_ids::EETechTreeTechID::kTechRoboticFarmUpgrade as i32;
    let researched = || {
        let tree = world.player_by_handle(player)?.objects.mTechnologies?;
        let node = world.tech().tree_get(tree, robotic)?;
        Some(world.tech().fields(node).mIsResearched)
    };
    match researched() {
        Some(true) => 0x33a,
        Some(false) => 0x2a,
        None => 0,
    }
}

/// `EEGetConversionCost(unit)`: the world table's conversion cost, at most the unit's power (the CBCC record's)
pub(super) fn conversion_cost_and_trace(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
) -> (i32, FormulaTrace) {
    (crate::units::unit_queries::UnitQueries { unit, class: 0 }).inspect_target_for(owner, |t| conversion_cost_in(&t))
}

pub(super) fn conversion_cost_in(t: &crate::units::unit_queries::Target<'_>) -> (i32, FormulaTrace) {
    use ee_data::world_constants::EEWorldConstant as W;
    let input = crate::combat::EeCombatConversionCostIn {
        cost: t.world.data.entry(W::kWorldConversionFaithCost as u32).mLongValue,
        power: t.stats().map_or(0, |s| s.mPower),
    };
    let trace = FormulaTrace::for_session(&t.world.shared);
    (trace.conversion_cost(&input), trace)
}
