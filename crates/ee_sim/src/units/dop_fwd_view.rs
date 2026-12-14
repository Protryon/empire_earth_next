//! Direct goal and class member calls during pointer repair and save operations.

#![cfg(not(test))]

use crate::units::dop_repair::EE_UNITS_DOP_ATTACKER_IS_OTHER;
use crate::units::dop_save::EE_UNITS_DOPS_FINDS_ACTION;
use crate::units::unit_save::EeUnitsUnitSaveIo;

/// The answer of the repair host's statement `op` when its member's body is Rust (None: the C++ host's).
pub(crate) fn dop_fwd(op: i32, unit: u64, a: u64) -> Option<i64> {
    Some(match op {
        // EEUnit::RepairPointers's 0; the area effects' items after their Clear: empty (units round 20)
        crate::units::dop_repair::EE_UNITS_DOP_BASE_REPAIR
        | crate::units::dop_repair::EE_UNITS_DOP_AREA_EFFECTS_ITEMS_CLEAR => 0,
        // `(EEComplexUnit*)theGoal->Attack().attacker != theUnit`
        EE_UNITS_DOP_ATTACKER_IS_OTHER => {
            i64::from(crate::combat::goal_attack::ee_combat_attack_of(a).attacker != unit)
        }
        _ => return None,
    })
}

/// The answer of the save operation's statement `op` on the complex unit `unit` when its member's body is Rust
/// (None: the callback's).
pub(crate) fn save_fwd(unit: u64, op: i32, io: &mut EeUnitsUnitSaveIo) -> Option<i32> {
    Some(match op {
        // `theComplex->GetUnitClass()->FindAction((unsigned long)io->i) != NULL`
        EE_UNITS_DOPS_FINDS_ACTION => {
            let action = crate::units::goal_fwd_view::find_action(crate::units::uai_fwd_view::class_of(unit), io.i);
            i32::from(action != 0)
        }
        _ => return None,
    })
}
