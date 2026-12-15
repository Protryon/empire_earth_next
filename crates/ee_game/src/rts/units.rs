//! RTS tile updates and unit IDs. The simulation owns unit initialization and lifetime.

use ee_sim::world::unit_fields::EeUnitsRtsUnitFields;

ee_base::cpp_shims! {
    trait UnitsCppShims;
    fn map_tile(map: usize, x: i32, y: i32) -> usize = registry::map_tile;
}

/// Game map access for tile updates.
#[cfg(not(test))]
mod registry {
    /// `map->GetTile(x, y)` (0 off the map; was EEComplexUnit.cpp's `ee_rtsucpp_map_tile`)
    pub(super) fn map_tile(map: usize, x: i32, y: i32) -> usize {
        crate::gamecpp::map::map_tile(map, i64::from(x), i64::from(y))
    }
}

/// The C++ shims and a unit's record.
pub trait UnitsCpp: UnitsCppShims {
    /// Reads the unit's `EeUnitsRtsUnitFields` from the `Units` arena; the tests' units are tables.
    fn with_unit_fields<R>(&mut self, unit: usize, f: impl FnOnce(&EeUnitsRtsUnitFields) -> R) -> R {
        crate::gamecpp::records::with_unit(unit, |u| f(&u.rts))
    }
    /// Mutates the unit's `EeUnitsRtsUnitFields` from the `Units` arena; the tests' units are tables.
    fn with_unit_fields_mut<R>(&mut self, unit: usize, f: impl FnOnce(&mut EeUnitsRtsUnitFields) -> R) -> R {
        crate::gamecpp::records::with_unit_mut(unit, |u| f(&mut u.rts))
    }
}

#[cfg(not(test))]
impl UnitsCpp for ee_base::shim::ShimFfi {}

/// No tile (`-10000`).
const OFF_MAP: i32 = -10000;

/// `RTSUnit::UpdateTile`: the map's tile at the unit's tile coordinates (off the map: none; no such tile: off the
/// map).
pub fn update_tile<C: UnitsCpp>(c: &mut C, unit: usize, map: usize) {
    let (tx, ty) = c.with_unit_fields(unit, |f| (f.mTileX, f.mTileY));
    if tx == OFF_MAP || ty == OFF_MAP {
        c.with_unit_fields_mut(unit, |f| f.mTile = None);
    } else {
        let tile = c.map_tile(map, tx, ty);
        c.with_unit_fields_mut(unit, |f| {
            if tile == 0 {
                f.mTileX = OFF_MAP;
                f.mTileY = OFF_MAP;
                f.mTile = None;
            } else {
                f.mTile = Some(ee_sim::ids::TilePos::new(tx as u16, ty as u16));
            }
        });
    }
}

#[cfg(not(test))]
pub(crate) mod ffi {
    use super::*;
    use core::ffi::c_void;
    use ee_base::shim::ShimFfi as Ffi;

    /// `RTSUnit::UpdateTile`.
    pub fn ee_rts_unit_update_tile(unit: *mut c_void, map: *mut c_void) {
        update_tile(&mut Ffi, unit as usize, map as usize)
    }
}

// ---- the unit registry's C++ entry points (RTSUnit.cpp; LLE round 11) ----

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
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct World {
        fields: BTreeMap<usize, Box<EeUnitsRtsUnitFields>>,
    }

    impl World {
        fn new() -> World {
            World::default()
        }
        fn unit(&mut self, u: usize) {
            let f = EeUnitsRtsUnitFields { mIsValid: true, ..Default::default() };
            self.fields.insert(u, Box::new(f));
        }
    }

    impl UnitsCpp for World {
        fn with_unit_fields<R>(&mut self, unit: usize, f: impl FnOnce(&EeUnitsRtsUnitFields) -> R) -> R {
            f(&self.fields[&unit])
        }
        fn with_unit_fields_mut<R>(&mut self, unit: usize, f: impl FnOnce(&mut EeUnitsRtsUnitFields) -> R) -> R {
            f(self.fields.get_mut(&unit).unwrap())
        }
    }

    impl UnitsCppShims for World {
        fn map_tile(&mut self, _map: usize, x: i32, _y: i32) -> usize {
            if x < 0 {
                0
            } else {
                0x77
            }
        }
    }

    #[test]
    fn update_tile_tracks_coordinates_and_off_map() {
        let mut w = World::new();
        w.unit(0x12);
        w.fields.get_mut(&0x12).unwrap().mTileX = 4;
        w.fields.get_mut(&0x12).unwrap().mTileY = 5;
        update_tile(&mut w, 0x12, 1);
        assert_eq!(w.fields[&0x12].mTile, Some(ee_sim::ids::TilePos::new(4, 5)));
        w.fields.get_mut(&0x12).unwrap().mTileX = -3;
        update_tile(&mut w, 0x12, 1);
        assert_eq!((w.fields[&0x12].mTile, w.fields[&0x12].mTileX), (None, OFF_MAP));
    }
}
