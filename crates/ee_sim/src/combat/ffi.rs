//! The C ABI the C++ unit methods call (`include/ee/EECombatFormulas.h`): one record in, the result back by value.
//! The caller owns every record; nothing is kept.

use crate::combat::*;

/// `EEUnit::TakeHit`'s damage effect test.
///
/// # Safety
/// `input` must point to a valid record.
pub unsafe fn ee_combat_damage_effect(input: *const EeCombatDamageEffectIn) -> i32 {
    damage_effect(&*input)
}

/// `EEUnitClass::Regenerate`.
///
/// # Safety
/// `input` must point to a valid record.
pub unsafe fn ee_combat_regenerate(input: *const EeCombatRegenerateIn) -> EeCombatRegenerateOut {
    regenerate(&*input)
}

/// `EEUnitClass::HealGarrison`'s timer.
///
/// # Safety
/// `input` must point to a valid record.
pub unsafe fn ee_combat_timer(input: *const EeCombatTimerIn) -> EeCombatTimerOut {
    timer(&*input)
}

/// A heal (`HealGarrison`, `EEUGHealUnit::Work`).
///
/// # Safety
/// `input` must point to a valid record.
pub unsafe fn ee_combat_heal(input: *const EeCombatHealIn) -> EeCombatHealOut {
    heal(&*input)
}

/// `EEUGHealUnit::Work`'s clock.
///
/// # Safety
/// `input` must point to a valid record.
pub unsafe fn ee_combat_heal_step(input: *const EeCombatHealStepIn) -> EeCombatHealStepOut {
    heal_step(&*input)
}

/// `EEGetConversionCost`.
///
/// # Safety
/// `input` must point to a valid record.
pub unsafe fn ee_combat_conversion_cost(input: *const EeCombatConversionCostIn) -> i32 {
    conversion_cost(&*input)
}

/// `UpdateConversion`'s clock and chance.
///
/// # Safety
/// `input` must point to a valid record.
pub unsafe fn ee_combat_conversion(input: *const EeCombatConversionIn) -> EeCombatConversionOut {
    conversion(&*input)
}

/// `EEGetBallisticPitch`.
///
/// # Safety
/// `input` must point to a valid record.
pub unsafe fn ee_combat_ballistic(input: *const EeCombatBallisticIn) -> EeCombatBallisticOut {
    ballistic(&*input)
}

/// `EEIsInRangeToHit`'s distance test.
///
/// # Safety
/// `input` must point to a valid record.
pub unsafe fn ee_combat_range(input: *const EeCombatRangeIn) -> i32 {
    range(&*input)
}

/// `EEIsInWorkReach`.
///
/// # Safety
/// `input` must point to a valid record.
pub unsafe fn ee_combat_work_reach(input: *const EeCombatReachIn) -> i32 {
    work_reach(&*input)
}

/// `EEIsInGatherReach`.
///
/// # Safety
/// `input` must point to a valid record.
pub unsafe fn ee_combat_gather_reach(input: *const EeCombatReachIn) -> i32 {
    gather_reach(&*input)
}

/// `EEUGHealUnit::IsInRange`.
pub fn ee_combat_within_range(distance_squared: f32, range: f32) -> i32 {
    within_range(distance_squared, range)
}
