//! The compound operations of the Rust contagion manager's and the calamity record's C++ hosts (game core lane,
//! round 9; were cases of EEContagionManager.cpp's `ee_contagion_world` and EECalamity.cpp's `EECalamityIoCall`): a
//! unit's reference, its calamity flags, the units near a unit, a unit's immunity, a calamity's index, the saved class
//! and tile. The units' references, the collector, the class lookup and the file I/O are Rust's (game core 26: were
//! EEContagionManager.cpp's `EECore9OpB5` cases); the host cases call these (`ee_gamecpp_contagion_*`, `ee_gamecpp_calamity_io_*`).
//!
//! Simulation code (RUST_PLAN 2.1): the near area's floors are `UMFloor`'s.

#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};

use ee_base::math::types::Ge3DPoint;
use ee_base::math::um;
use ee_sim::tech::contagion_store::{ee_contagion_unit_list_push, EeContagionUnitList};

use super::persistent::Pf;
use super::{h, ptr, O, P};

/// `kContagionNew` (static_assert'd in EEContagionManager.cpp).
const CG_CONTAGION_NEW: i64 = 4;

/// EE_CONTAGION_WORLD_REFERENCE: the unit referenced (`add`) or dereferenced.
#[no_mangle]
pub extern "C" fn ee_gamecpp_contagion_reference(unit: u64, add: u64) -> i64 {
    if add != 0 {
        super::unit_reference(unit as P);
    } else {
        super::unit_dereference(unit as P);
    }
    0
}

/// EE_CONTAGION_WORLD_MARK: the calamity's class flags set on (`set`) or cleared from the unit's complex unit.
#[no_mangle]
pub extern "C" fn ee_gamecpp_contagion_mark(unit: u64, calamity: u64, set: u64) -> i64 {
    let cx = crate::gamecpp::records::un(unit as P).mComplexUnit as P;
    let class = crate::gamecpp::records::cal_links(calamity as P).mClass as P;
    // SAFETY: the calamity's live class's record (`mClass->mClassFlags`)
    let flags = unsafe { (*crate::gamecpp::records::kl_fields(class)).mClassFlags };
    if cx != 0 {
        // SAFETY: the complex unit's record
        let f = unsafe { &mut (*crate::gamecpp::records::cx_fields(cx)).mCalamityFlags };
        *f = if set != 0 { *f | flags } else { *f & !flags };
    }
    0
}

/// The tile area a radius around a point covers (`U2DRectangle<long>`: bottom, left, right, top).
fn near_area(at: Ge3DPoint, radius: f32) -> [c_long; 4] {
    let left = um::floor(at.x - radius) as c_long;
    let top = um::floor(at.y - radius) as c_long;
    let right = um::floor(at.x + radius) as c_long;
    let bottom = um::floor(at.y + radius) as c_long;
    [bottom, left, right, top]
}

/// EE_CONTAGION_WORLD_NEAR (GetUnitsInArea): the units in the square of the radius around the unit, unless it is
/// inside a carrier.
#[no_mangle]
pub extern "C" fn ee_gamecpp_contagion_near(unit: u64, radius: f32, list: *mut c_void) -> i64 {
    let cx = unit as P;
    let mut at = Ge3DPoint::default();
    crate::gamecpp::gameops_direct::un_position(cx, &[ptr(&mut at)], &[]);
    if !crate::gamecpp::records::cx(cx).mContainer.is_null() {
        return 0;
    }
    // EEGetUnitsInRectangle(area, units, EEAnyUnit(), true)
    let [bottom, left, right, top] = near_area(at, radius);
    let mut units = Vec::new();
    ee_sim::units::uu_ffi::collect_units((left as i32, top as i32, right as i32, bottom as i32), |_| true, &mut units);
    for near in units {
        // SAFETY: the Rust's list
        unsafe { ee_contagion_unit_list_push(list as *mut EeContagionUnitList, near) };
    }
    0
}

/// EE_CONTAGION_WORLD_IMMUNE: the unit is immune (its effect 3 played on it, CONT's record first).
#[no_mangle]
pub extern "C" fn ee_gamecpp_contagion_immune(unit: u64) -> i64 {
    let cx = crate::gamecpp::records::un(unit as P).mComplexUnit as P;
    let mut effect: P = 0;
    if crate::gamecpp::gameops_direct::cx_get_effect(cx, &[3, ptr(&mut effect)], &[]) == 0 {
        return 0;
    }
    // SAFETY: the unit's record
    let id = unsafe { (*crate::gamecpp::records::un_rts(unit as P)).mUnitID };
    crate::gamecpp::calamity_capture::ee_gamecpp_capture_contagion_event(
        CG_CONTAGION_NEW as c_long,
        id as c_long,
        2,
        0.0,
        0.0,
    ); // CONT (TEST ONLY)
    if effect != 0 {
        crate::gamecpp::gameops_direct::eff_unit(cx, &[effect as i64, 0, 0, 0, 0], &[]);
    }
    1
}

/// EE_CONTAGION_WORLD_CALAMITY_INDEX: the calamity's index in the manager (-1: none).
#[no_mangle]
pub extern "C" fn ee_gamecpp_contagion_calamity_index(calamity: u64) -> i64 {
    let mut index: c_long = 0;
    let manager = super::calamity_objects::calamity_manager() as *mut c_void;
    // SAFETY: the live manager and calamity; `index` writable
    if unsafe {
        super::calamity_objects::ee_gamecpp_calamity_index(manager, calamity as P as *mut c_void, false, &mut index)
    } {
        index as i64
    } else {
        -1
    }
}

/// EE_CALAMITY_IO_CLASS: the class saved by id, or read by id and looked up.
#[no_mangle]
pub extern "C" fn ee_gamecpp_calamity_io_class(calamity: *mut c_void, file: *mut c_void, loading: bool) -> c_long {
    let (c, f) = (calamity as P, file as P);
    let links = crate::gamecpp::records::cal_links(c);
    if !loading {
        // SAFETY: the calamity's live class record
        let id = unsafe { (*crate::gamecpp::records::kl_fields(links.mClass as P)).mID };
        return Pf(f).write_ulong(id as c_ulong) as c_long;
    }
    let mut id: c_long = 0;
    let result = Pf(f).read_long(&mut id) as c_long;
    let manager = super::calamity_objects::calamity_manager() as *mut c_void;
    links.mClass = super::calamity_objects::ee_gamecpp_calamity_class_of(manager, id as c_ulong) as *mut _;
    result
}

/// EE_CALAMITY_IO_TILE_X / _Y: the place holder's coordinate saved as a long, or read into it.
#[no_mangle]
pub extern "C" fn ee_gamecpp_calamity_io_tile(
    calamity: *mut c_void,
    file: *mut c_void,
    loading: bool,
    y: bool,
) -> c_long {
    let tile = |c: P| {
        let t = &mut crate::gamecpp::records::cal_tail(c).mTilePlaceHolder1;
        if y {
            &mut t.mY
        } else {
            &mut t.mX
        }
    };
    if !loading {
        return Pf(file as P).write_long(*tile(calamity as P) as c_long) as c_long;
    }
    let mut value: c_long = 0;
    let result = Pf(file as P).read_long(&mut value) as c_long;
    *tile(calamity as P) = value as c_ulong;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_near_area_floors_each_side() {
        assert_eq!(near_area(Ge3DPoint::new(10.5, 20.25, 0.0), 2.0), [22, 8, 12, 18]);
        assert_eq!(near_area(Ge3DPoint::new(0.5, 0.5, 0.0), 1.0), [1, -1, 1, -1]);
    }
}
