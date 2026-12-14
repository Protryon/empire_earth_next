//! RTS unit initialization, tile updates and object lifetime. The simulation owns the player lists.

use ee_sim::world::unit::RtsUnitLink;
use ee_sim::world::unit_fields::EeUnitsRtsUnitFields;

ee_base::cpp_shims! {
    trait UnitsCppShims;
    // a unit
    fn store_remove(unit: usize) = ee_sim::units::unit_calls::shims::store_remove;
    fn unregister(unit: usize) = registry::unregister;
    fn map_tile(map: usize, x: i32, y: i32) -> usize = registry::map_tile;
}

/// Game map and registry access for unit cleanup.
#[cfg(not(test))]
mod registry {
    /// `map->GetTile(x, y)` (0 off the map; was EEComplexUnit.cpp's `ee_rtsucpp_map_tile`)
    pub(super) fn map_tile(map: usize, x: i32, y: i32) -> usize {
        crate::gamecpp::map::map_tile(map, i64::from(x), i64::from(y))
    }
    pub(super) fn unregister(unit: usize) {
        let id = crate::gamecpp::records::with_unit(unit, |u| u.rts.mUnitID);
        if id != super::NO_ID {
            ee_sim::units::ffi::ee_units_unregister(id, unit as *mut core::ffi::c_void);
        }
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
    /// Sets or clears the unit's owned tile-chain link (`Unit::tile_node`) and keeps `mTileNode` in sync.
    fn set_unit_tile_link(&mut self, unit: usize, link: Option<RtsUnitLink>) {
        crate::gamecpp::records::with_units_mut(|units| {
            let id = crate::gamecpp::records::unit_id_in(units, unit as u64).expect("live unit");
            let u = units.get_mut(id).expect("live unit");
            u.tile_node = link;
            u.rts.mTileNode = link.and_then(|_| ee_sim::ids::TileNodeHandle::from_u64(id.to_raw()));
        });
    }
}

#[cfg(not(test))]
impl UnitsCpp for ee_base::shim::ShimFfi {}

/// No tile (`-10000`).
const OFF_MAP: i32 = -10000;

/// `RTSUnit::Reset`: no id, no node, tile or neighbours, off the map, no owner, flags cleared.
pub fn reset<C: UnitsCpp>(c: &mut C, unit: usize) {
    c.with_unit_fields_mut(unit, |f| {
        f.mUnitID = 0xffff_ffff;
        f.mTileNode = None;
        f.mTile = None;
        f.mTileX = OFF_MAP;
        f.mTileY = OFF_MAP;
        f.mNext = None;
        f.mPrevious = None;
        f.mPlayer = None;
        f.mIsQueuedForDelete = false;
        f.mIsEditorSelected = false;
        f.mIsValid = false;
        f.mIsNodeFreed = false;
    });
    c.set_unit_tile_link(unit, None);
}

/// `RTSUnit::RTSUnit`'s body: reset, not valid, the node freed.
pub fn construct<C: UnitsCpp>(c: &mut C, unit: usize) {
    c.with_unit_fields_mut(unit, |f| {
        f.mObjectKind.mValue = 0;
        f.mInUnitStore = false;
    });
    reset(c, unit);
    c.with_unit_fields_mut(unit, |f| {
        f.mIsValid = false;
        f.mIsNodeFreed = true;
    });
}

/// `RTSUnit::Initialize`: reset, valid, a new link unless `linked` is 0.
pub fn initialize<C: UnitsCpp>(c: &mut C, unit: usize, linked: i32) {
    reset(c, unit);
    c.set_unit_tile_link(unit, (linked != 0).then(RtsUnitLink::default));
    c.with_unit_fields_mut(unit, |f| {
        f.mIsValid = true;
        f.mIsNodeFreed = false;
    });
}

/// `ESVERIFY_AT` of RTSUnit.cpp.
fn verify(ok: bool, line: u32, expression: &core::ffi::CStr) {
    if ok {
        return;
    }
    #[cfg(not(test))]
    ee_base::error::verify_bytes(b"C:\\EEX\\RTS Engine\\Units\\RTSUnit.cpp", line, expression.to_bytes());
    #[cfg(test)]
    panic!("verify {line}: {expression:?}");
}

/// `RTSUnit::FreeNode`: out of the registry and the store, the link deleted.
pub fn free_node<C: UnitsCpp>(c: &mut C, unit: usize) {
    verify(!c.with_unit_fields(unit, |f| f.mIsValid), 119, c"this->mIsValid == false");
    c.unregister(unit);
    c.store_remove(unit);
    c.set_unit_tile_link(unit, None);
    c.with_unit_fields_mut(unit, |f| f.mIsNodeFreed = true);
}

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

    /// `RTSUnit::RTSUnit`'s body.
    pub fn ee_rts_unit_construct(unit: *mut c_void) {
        construct(&mut Ffi, unit as usize)
    }

    /// `RTSUnit::Initialize`.
    pub fn ee_rts_unit_initialize(unit: *mut c_void, linked: i32) {
        initialize(&mut Ffi, unit as usize, linked)
    }

    /// `RTSUnit::Reset`.
    pub fn ee_rts_unit_reset(unit: *mut c_void) {
        reset(&mut Ffi, unit as usize)
    }

    /// `RTSUnit::FreeNode`.
    pub fn ee_rts_unit_free_node(unit: *mut c_void) {
        free_node(&mut Ffi, unit as usize)
    }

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
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    /// A small world: units with records and links, and a log of the virtual calls.
    #[derive(Default)]
    struct World {
        fields: BTreeMap<usize, Box<EeUnitsRtsUnitFields>>,
        links: BTreeMap<usize, Option<RtsUnitLink>>,
        log: RefCell<Vec<String>>,
    }

    impl World {
        fn new() -> World {
            World::default()
        }
        fn unit(&mut self, u: usize) {
            let f = EeUnitsRtsUnitFields { mIsValid: true, ..Default::default() };
            self.fields.insert(u, Box::new(f));
        }
        fn note(&self, s: String) {
            self.log.borrow_mut().push(s);
        }
    }

    impl UnitsCpp for World {
        fn with_unit_fields<R>(&mut self, unit: usize, f: impl FnOnce(&EeUnitsRtsUnitFields) -> R) -> R {
            f(&self.fields[&unit])
        }
        fn with_unit_fields_mut<R>(&mut self, unit: usize, f: impl FnOnce(&mut EeUnitsRtsUnitFields) -> R) -> R {
            f(self.fields.get_mut(&unit).unwrap())
        }
        fn set_unit_tile_link(&mut self, unit: usize, link: Option<RtsUnitLink>) {
            self.links.insert(unit, link);
            let id_raw = ee_sim::ids::UnitId::from_parts(unit as u32, 1).to_raw();
            self.fields.get_mut(&unit).unwrap().mTileNode =
                link.and_then(|_| ee_sim::ids::TileNodeHandle::from_u64(id_raw));
        }
    }

    impl UnitsCppShims for World {
        fn store_remove(&mut self, unit: usize) {
            self.note(format!("store_remove({unit})"));
        }
        fn unregister(&mut self, unit: usize) {
            self.note(format!("unregister({unit})"));
        }
        fn map_tile(&mut self, _map: usize, x: i32, _y: i32) -> usize {
            if x < 0 {
                0
            } else {
                0x77
            }
        }
    }

    #[test]
    fn free_node_and_update_tile() {
        let mut w = World::new();
        for u in [0x10, 0x12] {
            w.unit(u);
            initialize(&mut w, u, 1);
        }
        w.fields.get_mut(&0x10).unwrap().mIsValid = false;
        free_node(&mut w, 0x10);
        assert!(w.fields[&0x10].mIsNodeFreed);
        assert_eq!(w.fields[&0x10].mTileNode, None);
        // the tile
        w.fields.get_mut(&0x12).unwrap().mTileX = 4;
        w.fields.get_mut(&0x12).unwrap().mTileY = 5;
        update_tile(&mut w, 0x12, 1);
        assert_eq!(w.fields[&0x12].mTile, Some(ee_sim::ids::TilePos::new(4, 5)));
        w.fields.get_mut(&0x12).unwrap().mTileX = -3;
        update_tile(&mut w, 0x12, 1);
        assert_eq!((w.fields[&0x12].mTile, w.fields[&0x12].mTileX), (None, OFF_MAP));
    }
}
