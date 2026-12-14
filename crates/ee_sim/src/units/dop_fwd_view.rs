//! Direct goal and class member calls during pointer repair and save operations.

#![cfg(not(test))]

use crate::units::dop_save::EE_UNITS_DOPS_FINDS_ACTION;
use crate::units::unit_save::EeUnitsUnitSaveIo;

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
