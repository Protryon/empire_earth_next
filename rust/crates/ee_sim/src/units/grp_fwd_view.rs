//! EEGroup.cpp's hosts' statements that were one call of a unit, class, goal queue or continent manager member whose
//! inline body is one call of a Rust entry point (the units' lane, round 17, fork B): the groups' host
//! (`ee_units_group_host`), the active group bodies' (`ee_units_ag_host`) and the unit bodies' (`ee_units_uh_host`:
//! its units are ids, resolved as `UnitOf`/`ComplexOf` did) answered here with the entry point the member called,
//! before the C++ host is asked; their cases left the switches. As the members: a `long` truncated, a bool 0 or 1,
//! `CreateUnit`'s tile x and y in one word. A unit id that resolves to none is left to the C++ host.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_void;
use std::os::raw::c_long;

use crate::units::ag_host::{EE_UNITS_AG_ADD_TIME, EE_UNITS_AG_CAN_GET_TO, EE_UNITS_AG_HAS_ACTION};
use crate::units::group_host::EE_UNITS_GROUP_OP_CONTINENT_OF;
use crate::units::uai_fwd_view::{action_changed, class_of, start_action};
use crate::units::uh_body::*;
use crate::world::heads::UNIT_FIELDS;
use crate::world::layout::layout;
use crate::world::unit_class_fields::EeUnitsUnitClassLinks;
use crate::world::unit_fields::EeUnitsUnitFields;

fn long(v: i64) -> i64 {
    v as c_long as i64
}

/// `mComplexUnit`
///
/// # Safety
/// A live unit.
unsafe fn complex_of(unit: u64) -> u64 {
    // SAFETY: the caller's contract
    unsafe { (*((unit as usize + UNIT_FIELDS) as *const EeUnitsUnitFields)).mComplexUnit as u64 }
}

/// `class->FindAction(key) != NULL`
///
/// # Safety
/// A live class.
unsafe fn has_action(class: u64, key: i64) -> bool {
    // SAFETY: the caller's contract
    let script =
        unsafe { (*((class as usize + layout().class_links as usize) as *const EeUnitsUnitClassLinks)).mAIScript };
    crate::units::script::ee_units_script_find(script as u64, key as c_long as i32) != 0
}

/// The answer of the groups' host's statement `op` when its member's body is Rust (None: the C++ host's).
pub(crate) fn group_fwd(op: i32, a: u64) -> Option<i64> {
    Some(match op {
        // `gContinentManager.GetContinentID(theUnit)`
        EE_UNITS_GROUP_OP_CONTINENT_OF => {
            let r = crate::astar::world_view::cm_ptr();
            if r.is_null() {
                return None;
            }
            // SAFETY: the registered manager's record; the group's live unit
            i64::from(unsafe { crate::astar::cm_inline::ee_astar_cm_unit_continent_id(r, a) })
        }
        _ => return None,
    })
}

/// The answer of the active group bodies' host's statement `op` when its member's body is Rust (None: the C++
/// host's).
///
/// # Safety
/// As the host's: `a` the live unit (or class), `c` and `d` its values.
pub(crate) unsafe fn ag_fwd(op: i32, a: u64, c: i64, d: i64) -> Option<i64> {
    // SAFETY: the host's contract: each statement calls the member's Rust body on live objects, as its C++ did
    unsafe {
        Some(match op {
            // `theUnit->mGoalQueues[1].AddTime(1)`
            EE_UNITS_AG_ADD_TIME => {
                let q = *crate::units::goals::unit_queues(a).get(1)?;
                crate::units::goals::ee_units_gq_timer(q, 1, 1);
                0
            }
            EE_UNITS_AG_CAN_GET_TO => {
                i64::from(crate::astar::cm_unit::ee_astar_cm_can_get_to(a, c as c_long, d as c_long))
            }
            EE_UNITS_AG_HAS_ACTION => i64::from(has_action(a, c)),
            _ => return None,
        })
    }
}

/// The answer of the unit bodies' host's statement `op` when its member's body is Rust (None: the C++ host's).
///
/// # Safety
/// As the host's: `a` a unit id (or a class index), `b` a unit, `c` and `d` values.
pub(crate) unsafe fn uh_fwd(op: i32, a: u64, b: u64, c: i64, d: i64) -> Option<i64> {
    use crate::units::cu_body::game::ee_units_cu_body;
    let p = |h: u64| h as usize as *mut c_void;
    // `UnitOf(a)` / `ComplexOf(a)` (the registry's unit of the id a; None for none)
    let id = || match crate::units::goal_spec::resolve(a as u32) {
        0 => None,
        u => Some(u),
    };
    // SAFETY: the host's contract: each statement calls the member's Rust body on live objects, as its C++ did
    unsafe {
        Some(match op {
            EE_UNITS_UH_NEAREST_TOWN => {
                ee_units_cu_body(crate::units::cu_world::EE_UNITS_CU_DO_FIND_NEAREST_TOWN, p(id()?), 0, 0, 0)
            }
            EE_UNITS_UH_START_ACTION => start_action(complex_of(id()?), c),
            EE_UNITS_UH_ACTION_CHANGED => {
                let complex = complex_of(id()?);
                action_changed(class_of(complex), complex)
            }
            EE_UNITS_UH_C_START_ACTION => start_action(id()?, c),
            EE_UNITS_UH_C_ACTION_CHANGED => {
                let unit = id()?;
                action_changed(class_of(unit), unit)
            }
            // `gUnitClassTable[a]->CreateUnit(c, d, b, false, NULL)`
            EE_UNITS_UH_CREATE_BUILDING => {
                // SAFETY: the database's classes, live while the bodies run
                let t = crate::world::view::WorldRead::begin();
                let class = crate::world::view::ClassView::by_index(&t, a as c_long as usize)?.handle();
                let tile = (long(c) as u32 as u64 | ((long(d) as u32 as u64) << 32)) as i64;
                crate::units::uc_fwd_view::create_unit(class, 0, tile, long(b as i64), false)
            }
            EE_UNITS_UH_SET_BUILT => {
                ee_units_cu_body(crate::units::cu_body::EE_UNITS_CU_DO_SET_BUILT, p(complex_of(b)), 1, 0, 1);
                0
            }
            EE_UNITS_UH_IS_TRANSPORT => {
                let w = crate::units::uc_is::EE_UNITS_UC_IS_TRANSPORT;
                i64::from(crate::units::uc_is::ee_units_uc_is(class_of(id()?), w))
            }
            _ => return None,
        })
    }
}
