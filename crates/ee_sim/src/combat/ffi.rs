//! The C ABI the C++ unit methods call (`include/ee/EECombatFormulas.h`): one record in, the result back by value.
//! The caller owns every record; nothing is kept.

use crate::combat::*;

/// # Safety
/// `input` must point to a valid record.
unsafe fn read<'a, T>(input: *const T) -> &'a T {
    // SAFETY: the caller's contract
    unsafe { &*input }
}

/// `EEUnit::TakeHit`'s damage effect test.
///
/// # Safety
/// `input` must point to a valid record.
#[no_mangle]
pub unsafe extern "C" fn ee_combat_damage_effect(input: *const EeCombatDamageEffectIn) -> i32 {
    damage_effect(unsafe { read(input) })
}

/// `EEUnitClass::Regenerate`.
///
/// # Safety
/// `input` must point to a valid record.
#[no_mangle]
pub unsafe extern "C" fn ee_combat_regenerate(input: *const EeCombatRegenerateIn) -> EeCombatRegenerateOut {
    regenerate(unsafe { read(input) })
}

/// `EEUnitClass::HealGarrison`'s timer.
///
/// # Safety
/// `input` must point to a valid record.
#[no_mangle]
pub unsafe extern "C" fn ee_combat_timer(input: *const EeCombatTimerIn) -> EeCombatTimerOut {
    timer(unsafe { read(input) })
}

/// A heal (`HealGarrison`, `EEUGHealUnit::Work`).
///
/// # Safety
/// `input` must point to a valid record.
#[no_mangle]
pub unsafe extern "C" fn ee_combat_heal(input: *const EeCombatHealIn) -> EeCombatHealOut {
    heal(unsafe { read(input) })
}

/// `EEUGHealUnit::Work`'s clock.
///
/// # Safety
/// `input` must point to a valid record.
#[no_mangle]
pub unsafe extern "C" fn ee_combat_heal_step(input: *const EeCombatHealStepIn) -> EeCombatHealStepOut {
    heal_step(unsafe { read(input) })
}

/// `EEGetConversionCost`.
///
/// # Safety
/// `input` must point to a valid record.
#[no_mangle]
pub unsafe extern "C" fn ee_combat_conversion_cost(input: *const EeCombatConversionCostIn) -> i32 {
    conversion_cost(unsafe { read(input) })
}

/// `UpdateConversion`'s clock and chance.
///
/// # Safety
/// `input` must point to a valid record.
#[no_mangle]
pub unsafe extern "C" fn ee_combat_conversion(input: *const EeCombatConversionIn) -> EeCombatConversionOut {
    conversion(unsafe { read(input) })
}

/// `EEGetBallisticPitch`.
///
/// # Safety
/// `input` must point to a valid record.
#[no_mangle]
pub unsafe extern "C" fn ee_combat_ballistic(input: *const EeCombatBallisticIn) -> EeCombatBallisticOut {
    ballistic(unsafe { read(input) })
}

/// `EEIsInRangeToHit`'s distance test.
///
/// # Safety
/// `input` must point to a valid record.
#[no_mangle]
pub unsafe extern "C" fn ee_combat_range(input: *const EeCombatRangeIn) -> i32 {
    range(unsafe { read(input) })
}

/// `EEIsInWorkReach`.
///
/// # Safety
/// `input` must point to a valid record.
#[no_mangle]
pub unsafe extern "C" fn ee_combat_work_reach(input: *const EeCombatReachIn) -> i32 {
    work_reach(unsafe { read(input) })
}

/// `EEIsInGatherReach`.
///
/// # Safety
/// `input` must point to a valid record.
#[no_mangle]
pub unsafe extern "C" fn ee_combat_gather_reach(input: *const EeCombatReachIn) -> i32 {
    gather_reach(unsafe { read(input) })
}

/// `EEUGHealUnit::IsInRange`.
#[no_mangle]
pub extern "C" fn ee_combat_within_range(distance_squared: f32, range: f32) -> i32 {
    within_range(distance_squared, range)
}
