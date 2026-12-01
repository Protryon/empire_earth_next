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

use crate::tech::calamity_class::EeCalamityClassFields;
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
            // units round 20 (EEGroup.cpp deleted): one Rust call or record read each
            // `UnitOf(a)->mComplexUnit`'s AddBuildTarget / OrderRepair of `UnitOf(b)`
            EE_UNITS_UH_ADD_BUILD_TARGET | EE_UNITS_UH_ORDER_REPAIR => {
                use crate::units::cu_cargo::{EE_UNITS_CU_DO_ADD_BUILD_TARGET, EE_UNITS_CU_DO_ORDER_REPAIR};
                let what = if op == EE_UNITS_UH_ADD_BUILD_TARGET {
                    EE_UNITS_CU_DO_ADD_BUILD_TARGET
                } else {
                    EE_UNITS_CU_DO_ORDER_REPAIR
                };
                let target = crate::units::goal_spec::resolve(b as u32);
                ee_units_cu_body(what, p(complex_of(id()?)), target as i64, 0, 0);
                0
            }
            // `ee_units_unit_set_goal(ComplexOf(a), goal b, 0, 0)`
            EE_UNITS_UH_SET_GOAL => {
                crate::units::goals::ee_units_unit_set_goal(id()?, b, false, 0);
                0
            }
            // calamity class `b`'s `mClassEnum`, `mIsCastByAllSelected` (its record at its address: no vtable)
            EE_UNITS_UH_CLASS_ENUM => (*(b as *const EeCalamityClassFields)).mClassEnum as i32 as i64,
            EE_UNITS_UH_CAST_BY_ALL => {
                crate::units::rec::flag(std::ptr::addr_of!((*(b as *const EeCalamityClassFields)).mIsCastByAllSelected))
            }
            // `ee_units_ag_split_calamity_casters(ActiveOf(a), b, node c, d == -1 ? NULL : UnitOf(d))`
            EE_UNITS_UH_SPLIT_CASTERS => {
                let target = if d as u32 != u32::MAX { crate::units::goal_spec::resolve(d as u32) } else { 0 };
                crate::units::ag_host::ee_units_ag_split_calamity_casters(a, b, c as u64, target);
                0
            }
            // `UnitOf(a)->mUnitClass->CanBeAttacked() && EEDamageFactor(its mFamily, c) > 0`
            EE_UNITS_UH_ATTACKABLE => {
                let class = &*crate::units::rec::class(id()?);
                i64::from(
                    crate::world::unit_fields::bool_byte(std::ptr::addr_of!(class.mIsFlare)) == 0
                        && crate::combat::damage_table::ee_combat_damage_factor(class.mFamily as i32, long(c) as i32)
                            > 0.0,
                )
            }
            // node `b`'s `mData->mMakesUnit`
            EE_UNITS_UH_NODE_MAKES_UNIT => {
                crate::units::rec::flag(std::ptr::addr_of!((*crate::units::rec::node_data(b)).mMakesUnit))
            }
            // `EEIsEpochID(c)`
            EE_UNITS_UH_IS_EPOCH => {
                i64::from(long(c) >= 0 && long(c) < i64::from(crate::tech::tech_ids::ee_tech_epoch_count()))
            }
            // goal `b`'s `IsLoadGarrisonValid()`
            EE_UNITS_UH_LOAD_VALID => i64::from(
                crate::units::goal_calls::ee_units_goal_field(
                    crate::units::rust_goal::EE_UNITS_GOAL_LOAD_FIELDS,
                    b as usize as *const _,
                    4,
                ) != 0,
            ),
            // `ComplexOf(a)->GetLoadGoal()` (mActiveGoal)
            EE_UNITS_UH_LOAD_GOAL => (*crate::units::rec::complex(id()?)).mActiveGoal as usize as i64,
            // `EEPatrolGoalCast(ComplexOf(a)->GetGoal())`, `EEGatherGoalCast(ComplexOf(a)->GetLoadGoal())`: the goal when
            // it is of the kind (kGoalPatrol 9, kGoalGather 6), else NULL
            EE_UNITS_UH_PATROL_GOAL | EE_UNITS_UH_LOAD_GATHER_GOAL => {
                let cx = &*crate::units::rec::complex(id()?);
                let (goal, kind) = if op == EE_UNITS_UH_PATROL_GOAL {
                    (cx.mGoalState as usize, 9)
                } else {
                    (cx.mActiveGoal as usize, 6)
                };
                if goal != 0 && crate::units::goal_obj::goal_kind_at(goal) == kind {
                    goal as i64
                } else {
                    0
                }
            }
            // goal `b`'s `GetPatrolGroup()`, `GetGatherResource()` (goal_obj.rs)
            EE_UNITS_UH_GOAL_PATROL_GROUP | EE_UNITS_UH_GATHER_RESOURCE => {
                use crate::units::rust_goal::{EE_UNITS_GOAL_GATHER_FIELDS, EE_UNITS_GOAL_PATROL_GROUP};
                let what = if op == EE_UNITS_UH_GOAL_PATROL_GROUP {
                    EE_UNITS_GOAL_PATROL_GROUP
                } else {
                    EE_UNITS_GOAL_GATHER_FIELDS
                };
                crate::units::goal_obj::ee_units_goal_call(what, b as usize as *const _, 0, 0, std::ptr::null_mut())
            }
            _ => return None,
        })
    }
}
