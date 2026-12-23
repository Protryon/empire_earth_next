//! Unit class statements use simulation-owned records and the live camera snapshot.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]
// a constant not in scope would be a binding pattern: refuse it
#![deny(unreachable_patterns, non_snake_case)]

use crate::combat::captured::FormulaTrace;
use crate::ids::UnitHandle;

pub(super) fn erupt_at(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    position: [f32; 3],
    sim_world: &mut crate::World,
) {
    crate::units::goals::CombatOrder::Ground { point: position, flag: false }.assign(
        owner,
        UnitHandle::from_u64(unit),
        sim_world,
    );
}

/// `EEUGRust::NewUnloadTransport(transport, x, y, false)`
pub(super) fn new_unload(
    owner: &dyn crate::world::game_hooks::GameWorld,
    transport: u64,
    [x, y]: [i32; 2],
    sim_world: &mut crate::World,
) -> crate::ids::GoalId {
    crate::units::goal_calls::unload_in(owner, false, transport, [x, y], sim_world)
}

/// `EEGetConversionCost(unit)`: the world table's conversion cost, at most the unit's power (the CBCC record's)
pub(super) fn conversion_cost_and_trace(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    sim_world: &crate::World,
) -> (i32, FormulaTrace) {
    (crate::units::unit_queries::UnitQueries { unit, class: None }).inspect_target_for(
        owner,
        |t| conversion_cost_in(&t),
        sim_world,
    )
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
