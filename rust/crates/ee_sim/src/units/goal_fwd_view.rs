//! EEUGRust.cpp's hosts' statements that were one call of a unit, class or continent manager member whose inline
//! body is one call of a Rust entry point (the units' lane, round 17, fork B): the goals' host (`GoalOp`, asked
//! through [`goal_view`](super::goal_view::goal_view)) and the tree gathering's (`ee_units_gt_host`) answered here
//! with the entry point the member called, before the C++ host is asked; their cases left the switches. As the
//! members: a `long` truncated, a bool 0 or 1; the class kind casts (`EEUnitClassOfKind`) are the class itself.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use std::os::raw::c_long;

use crate::units::goal_split::{
    EE_UNITS_GOAL_HOST_X_AIRPLANE_UNLOAD_TILES, EE_UNITS_GOAL_HOST_X_FIND_ACTION, EE_UNITS_GOAL_HOST_X_PATH_AREA_AT,
    EE_UNITS_GOAL_HOST_X_TRANSPORT_UNLOAD_TILES,
};
use crate::units::rust_goal::{
    EeUnitsGoalIo, EE_UNITS_GOAL_HOST_FACES_POINT, EE_UNITS_GOAL_HOST_FACES_TARGET, EE_UNITS_GOAL_HOST_FIND_STORAGE,
};
use crate::units::uai_fwd_view::class_of;
use crate::units::uu_gather_tree::{EE_UNITS_GT_HAS_GATHER_POINT, EE_UNITS_GT_IS_DROP_SITE};
use crate::world::layout::layout;
use crate::world::unit_class_fields::EeUnitsUnitClassLinks;

/// `class->FindAction(key)`
///
/// # Safety
/// A live class.
pub(crate) unsafe fn find_action(class: u64, key: i64) -> u64 {
    // SAFETY: the caller's contract
    let script =
        unsafe { (*((class as usize + layout().class_links as usize) as *const EeUnitsUnitClassLinks)).mAIScript };
    crate::units::script::ee_units_script_find(script as u64, key as c_long as i32)
}

/// The answer of the goals' host's statement `op` when its member's body is Rust (None: the C++ host's).
///
/// # Safety
/// As the host's: `a` the goal's live complex unit, `b` its target, `io` the operation's values (`text` the four
/// tiles of the unload tiles' statements).
pub(crate) unsafe fn goal_fwd(op: i32, a: u64, b: u64, io: &mut EeUnitsGoalIo) -> Option<i64> {
    // SAFETY: the host's contract: each statement calls the member's Rust body on live objects, as its C++ did
    unsafe {
        Some(match op {
            // units round 20 (fork C): the unit's Dereference (its count, cu_fwd_view.rs) and the owner's patrol group
            // (player_body.rs)
            crate::units::rust_goal::EE_UNITS_GOAL_HOST_REFERENCE => {
                crate::units::cu_fwd_view::unit_reference(a);
                0
            }
            crate::units::goal_split::EE_UNITS_GOAL_HOST_X_TELL_GROUP => {
                let unit = (a as usize + crate::world::heads::COMPLEX_UNIT_FIELDS)
                    as *const crate::world::unit_fields::EeUnitsComplexUnitFields;
                let at = [io.f[0], io.f[1], io.f[2]];
                crate::units::group_host::ee_units_group_tell((*unit).mActiveGroup.cast(), a as usize as *mut _, &at);
                0
            }
            crate::units::rust_goal::EE_UNITS_GOAL_HOST_DEREFERENCE => {
                crate::units::cu_fwd_view::unit_dereference(a);
                0
            }
            crate::units::rust_goal::EE_UNITS_GOAL_HOST_PLAYER_GROUP => {
                crate::units::player_body::game::ee_units_player_body(
                    crate::units::cu_fwd_view::owner(a) as usize as *mut std::ffi::c_void,
                    crate::units::player_body::EE_UNITS_PLAYER_DO_PATROL_GROUP,
                    b as std::os::raw::c_ulong as u64,
                    0,
                    0,
                    0.0,
                )
            }
            EE_UNITS_GOAL_HOST_FACES_TARGET => {
                i64::from(crate::units::ucn_noted::ee_units_ucn_faces_target(class_of(a), a, b, false))
            }
            EE_UNITS_GOAL_HOST_FACES_POINT => {
                i64::from(crate::units::ucn_noted::ee_units_ucn_faces_point(class_of(a), a, io.f[0], io.f[1], false))
            }
            // `gContinentManager.GetPathAreaAt(unit)`
            EE_UNITS_GOAL_HOST_X_PATH_AREA_AT => {
                let r = crate::astar::world_view::cm_ptr();
                if r.is_null() {
                    return None;
                }
                crate::astar::cm_inline::ee_astar_cmq_unit_area_at(r, 3, a) as i64
            }
            // `FindUnloadTiles(unit, &tiles[0], &tiles[1], &tiles[2], &tiles[3])` (the tiles at `text`)
            EE_UNITS_GOAL_HOST_X_TRANSPORT_UNLOAD_TILES | EE_UNITS_GOAL_HOST_X_AIRPLANE_UNLOAD_TILES => {
                let t = io.text as *mut [c_long; 2];
                crate::units::ucn_noted::ee_units_ucn_unload_tiles(class_of(a), a, t, t.add(1), t.add(2), t.add(3));
                0
            }
            EE_UNITS_GOAL_HOST_FIND_STORAGE => {
                crate::units::ucn_noted::ee_units_ucn_find_storage(class_of(a), a, io.i[0] != 0) as i64
            }
            EE_UNITS_GOAL_HOST_X_FIND_ACTION => find_action(class_of(a), io.i[0]) as i64,
            _ => return None,
        })
    }
}

/// The answer of the tree gathering's host's statement `op` when its member's body is Rust (None: the C++ host's).
///
/// # Safety
/// As the host's: `a` a live unit, `b` a resource.
pub(crate) unsafe fn gt_fwd(op: i32, a: u64, b: u64) -> Option<i64> {
    // SAFETY: the host's contract
    unsafe {
        Some(match op {
            EE_UNITS_GT_IS_DROP_SITE => {
                let w = crate::units::uc_is::EE_UNITS_UC_IS_DROP_SITE;
                i64::from(crate::units::uc_is::ee_units_uc_is(class_of(a), w))
            }
            EE_UNITS_GT_HAS_GATHER_POINT => {
                i64::from(crate::units::ucn_noted::ee_units_ucn_has_gather_point(class_of(a), a, b))
            }
            _ => return None,
        })
    }
}
