//! RTS unit IDs. The simulation owns unit initialization, placement and lifetime.

use ee_sim::world::unit_fields::EeUnitsRtsUnitFields;

/// The id of a unit without one.
const NO_ID: u32 = 0xffff_ffff;

/// `RTSResolveUnitID`: the registered unit of an id (NULL for the no-id value or an unregistered id).
pub fn ee_rts_unit_resolve(id: u32) -> *mut core::ffi::c_void {
    if id == NO_ID {
        return core::ptr::null_mut();
    }
    ee_sim::units::ffi::ee_units_resolve(id)
}

/// `RTSResolveUnitID` for a holder whose reference kept the unit alive: a unit invalidated since (out of every list)
/// still resolves, the original's holders kept pointers (the active lists' reference changes).
pub(crate) fn ee_rts_unit_resolve_referenced(id: u32) -> *mut core::ffi::c_void {
    if id == NO_ID {
        return core::ptr::null_mut();
    }
    ee_sim::units::ffi::ee_units_resolve_referenced(id)
}

/// Report a missing ID once. A unit without an ID cannot be resolved.
pub fn unit_handle_id(fields: &EeUnitsRtsUnitFields) -> u32 {
    static REPORTED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
    let id = fields.mUnitID;
    if id == NO_ID && !REPORTED.swap(true, core::sync::atomic::Ordering::Relaxed) {
        eprintln!("EE-HANDLE: a handle to a unit without an id ({fields:p}): it resolves to nothing");
    }
    id
}

// (`RTSUnit::Describe`, `DescribeLong`: ee_sim units eu_describe.rs rts_text, units round 22)

#[cfg(test)]
mod tests {
    #[test]
    fn handles_preserve_the_full_id_and_unassigned_sentinel() {
        for id in [0, 0x8000_0000, NO_ID] {
            let fields = EeUnitsRtsUnitFields { mUnitID: id, ..Default::default() };
            assert_eq!(unit_handle_id(&fields), id);
        }
    }

    #[test]
    fn the_no_id_value_resolves_to_nothing() {
        assert!(ee_rts_unit_resolve(NO_ID).is_null());
    }

    use super::*;
}
