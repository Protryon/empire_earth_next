//! Pure-Rust ownership of `EEUnit` and `EEComplexUnit` lifecycle over `ee_sim::world::unit::Units`
//! (`Arena<UnitId, UnitEntry>`, replacing `UMemoryPool<EEComplexUnit>`, `UList<EEComplexUnit*>::sNodePool`,
//! `Empire Earth.cpp`, and `EEWorldLayout.cpp`).

#![allow(non_snake_case)]
#![cfg_attr(test, allow(unused_imports, dead_code))]

use core::ffi::c_void;
use core::mem::{offset_of, size_of};
use core::ptr::{addr_of_mut, null_mut};

use ee_base::record_head::EeRecordBase;
use ee_sim::world::unit::{Unit, UnitPhysicalModel};
use ee_sim::world::EeWorldLayout;

/// cbindgen:ignore
#[cfg(not(test))]
mod runtime {
    use super::*;

    use crate::gamecpp::unit_ai_host::rtsucpp_link_delete as ee_rtsucpp_link_delete;
    use crate::gamecpp::unit_complex_host::cu_leaked_push as ee_units_cu_leaked_push;
    use crate::rts::units::ffi::ee_rts_unit_construct;
    use crate::screens::area_effect_ffi::ee_screens_ael_clear;
    use ee_base::error::ee_error_verify;
    use ee_render::ge::modobj::ee_ge_pm_set_model;
    use ee_sim::units::eu_more::game::ee_units_eu_more;
    use ee_sim::units::goals::{ee_units_gq_copy, ee_units_gq_free, ee_units_gq_new};
    use ee_sim::units::unit_calls::game::ee_units_unit_call;
    use ee_sim::units::us_fill::game::ee_units_store_remove_object;
    use ee_sim::world::heads::ee_world_record_bases_check;
    use ee_sim::world::unit_arrays::ee_units_cu_arrays_free;

    use ee_sim::units::eu_more::{
        EE_UNITS_EUM_DO_CONSTRUCT, EE_UNITS_EUM_DO_CONSTRUCT_COMPLEX, EE_UNITS_EUM_DO_DESTROY, EE_UNITS_EUM_DO_INIT_AT,
    };
    use ee_sim::units::unit_calls::EE_UNITS_VC_FREE_NODE;

    /// In-place `EEUnit::EEUnit` on a freshly allocated arena [`Unit`].
    unsafe fn init_unit(u: *mut Unit) {
        ee_rts_unit_construct(u.cast());
        ee_units_eu_more(EE_UNITS_EUM_DO_CONSTRUCT, u.cast(), null_mut(), 0, 0);
    }

    /// In-place `EEUnit::~EEUnit`.
    unsafe fn drop_unit(u: *mut Unit) {
        ee_units_eu_more(EE_UNITS_EUM_DO_DESTROY, u.cast(), null_mut(), 0, 0);
        (*u).rts.mObjectKind.mValue = 0;
        if (*u).rts.mIsValid {
            ee_error_verify(c"Empire Earth.cpp".as_ptr(), 62, c"this->mIsValid == false".as_ptr());
        }
        ee_units_store_remove_object(u as usize as u64);
        let node = (*u).rts.mTileNode as usize;
        if node != 0 {
            ee_rtsucpp_link_delete(node);
            (*u).rts.mTileNode = null_mut();
        }
    }

    /// In-place `EEComplexUnit::EEComplexUnit` on a freshly allocated arena [`Unit`].
    unsafe fn init_complex(u: *mut Unit) {
        init_unit(u);
        (*u).waypoints = Box::into_raw(Box::<ee_sim::units::waypoints::EeUnitsWaypoints>::default()) as usize;
        ee_units_eu_more(EE_UNITS_EUM_DO_CONSTRUCT_COMPLEX, u.cast(), null_mut(), 0, 0);
    }

    /// In-place `EEComplexUnit::~EEComplexUnit`.
    unsafe fn drop_complex(u: *mut Unit) {
        ee_units_unit_call(EE_UNITS_VC_FREE_NODE, u.cast(), 0, 0, 0, 0);
        ee_screens_ael_clear(addr_of_mut!((*u).complex.mAffectingAreaEffects).cast());
        ee_screens_ael_clear(addr_of_mut!((*u).complex.mAreaEffects).cast());
        ee_units_cu_arrays_free(u.cast());
        if (*u).waypoints != 0 {
            drop(Box::from_raw((*u).waypoints as *mut ee_sim::units::waypoints::EeUnitsWaypoints));
            (*u).waypoints = 0;
        }
        // Reverse member destruction order: mPhysicalModel, mContacts, mGoalQueues, EEUnit.
        ee_ge_pm_set_model(addr_of_mut!((*u).physical_model.model).cast(), null_mut());
        (*u).clear_contacts();
        clear_goal_queues(u);
        drop_unit(u);
    }

    unsafe fn clear_goal_queues(u: *mut Unit) {
        for q in (*u).drain_goal_queues() {
            ee_units_gq_free(q as *mut ee_sim::units::goals::EeUnitsGoalQueue);
        }
    }

    unsafe fn resize_goal_queues(u: *mut Unit, new_len: usize) {
        let cur = (*u).goal_queues().len();
        if new_len < cur {
            for _ in new_len..cur {
                if let Some(q) = (*u).pop_goal_queue() {
                    ee_units_gq_free(q as *mut ee_sim::units::goals::EeUnitsGoalQueue);
                }
            }
        } else if new_len > cur {
            let proto = ee_units_gq_new(u as usize as u64);
            for _ in cur..new_len {
                (*u).push_goal_queue(ee_units_gq_copy(proto) as usize);
            }
            ee_units_gq_free(proto);
        }
    }

    fn alloc_unit(complex: bool, pooled: bool) -> u64 {
        let (_, handle) =
            crate::sim_world::with_world_mut(|w| w.units_mut().insert(Box::new(Unit::new(complex)), pooled));
        handle
    }

    fn remove_unit_handle(handle: u64) {
        let _ = crate::sim_world::with_world_mut(|w| w.units_mut().remove_by_handle(handle));
    }

    // ---- Public Rust entry points replacing Empire Earth.cpp & EEWorldLayout.cpp

    pub(crate) unsafe fn unit_new() -> u64 {
        let handle = alloc_unit(false, false);
        init_unit(handle as usize as *mut Unit);
        handle
    }

    pub(crate) unsafe fn unit_create(cls: *mut c_void, x: i32, y: i32, player: *mut c_void) -> u64 {
        let u = unit_new() as usize as *mut c_void;
        let xy = ((x as u32) as i64) | (((y as u32) as u64) << 32) as i64;
        ee_units_eu_more(EE_UNITS_EUM_DO_INIT_AT, u, cls, xy, player as usize as i64);
        u as usize as u64
    }

    pub(crate) unsafe fn unit_delete(unit: *mut c_void) {
        if !unit.is_null() {
            let handle = unit as usize as u64;
            drop_unit(unit as *mut Unit);
            remove_unit_handle(handle);
        }
    }

    pub(crate) unsafe fn complex_pool_op(op: i32, unit: *mut c_void, a: u64, b: i64, _c: i64) -> i64 {
        use ee_sim::units::cu_cargo::EE_UNITS_CU_CONTACT_ADD_HEAD;
        use ee_sim::units::cu_life::*;
        use ee_sim::units::cu_small::*;
        use ee_sim::units::cu_world::*;
        use ee_sim::units::u12a_small::*;
        let handle = unit as usize as u64;
        match op {
            EE_UNITS_CU_T_POOL_NEW => {
                let new_handle = alloc_unit(true, b == 0);
                init_complex(new_handle as usize as *mut Unit);
                new_handle as i64
            }
            EE_UNITS_CU_T_NODE_POOL_SET_SIZE | EE_UNITS_CU_T_NODE_POOL_DUMP_STATS | EE_UNITS_CU_T_POOL_DUMP_STATS => 0,
            EE_UNITS_CU_T_POOL_SET_SIZE
            | EE_UNITS_CU_CONTACT_ADD_HEAD
            | EE_UNITS_CU_CONTACTS_CLEAR
            | EE_UNITS_CU_CONTACTS_REMOVE => crate::sim_world::with_world_mut(|w| {
                let units = w.units_mut();
                match op {
                    EE_UNITS_CU_T_POOL_SET_SIZE => {
                        units.preallocate(b.max(0) as usize);
                        1
                    }
                    EE_UNITS_CU_CONTACT_ADD_HEAD => {
                        if let Some(u) = units.get_by_handle_mut(handle) {
                            u.add_contact_head(a);
                        }
                        0
                    }
                    EE_UNITS_CU_CONTACTS_CLEAR => {
                        if let Some(u) = units.get_by_handle_mut(handle) {
                            u.clear_contacts();
                        }
                        0
                    }
                    EE_UNITS_CU_CONTACTS_REMOVE => {
                        if let Some(u) = units.get_by_handle_mut(handle) {
                            u.remove_contact(a);
                        }
                        0
                    }
                    _ => 0,
                }
            }),
            EE_UNITS_CU_T_POOL_RELEASE => {
                let mut entries = crate::sim_world::with_world_mut(|w| w.units_mut().drain_all());
                for entry in entries.iter_mut().rev() {
                    let ptr: *mut Unit = &mut *entry.unit;
                    if entry.unit.is_complex_alloc() {
                        drop_complex(ptr);
                    } else {
                        drop_unit(ptr);
                    }
                }
                drop(entries);
                0
            }
            EE_UNITS_CU_S_LEAKED_GET => {
                let handles = crate::gamecpp::records::with_units(|u| u.pooled_handles());
                for h in handles {
                    ee_units_cu_leaked_push(h as usize);
                }
                0
            }
            EE_UNITS_CU_S_POOL_DELETE => {
                if !unit.is_null() {
                    drop_complex(unit as *mut Unit);
                    remove_unit_handle(handle);
                }
                0
            }
            EE_UNITS_CU_RESET_GOAL_QUEUES => {
                clear_goal_queues(unit as *mut Unit);
                0
            }
            EE_UNITS_CU_RESIZE_GOAL_QUEUES => {
                resize_goal_queues(unit as *mut Unit, b as usize);
                0
            }
            _ => 0,
        }
    }

    /// Replaces `EEWorldLayout.cpp`'s `ee_world_layout_fill`.
    pub(crate) unsafe fn world_layout_fill(out: *mut EeWorldLayout) {
        let bases = [
            EeRecordBase {
                class: c"EEUnit".as_ptr(),
                record: c"EeUnitsRtsUnitFields".as_ptr(),
                offset: offset_of!(Unit, rts) as u64,
            },
            EeRecordBase {
                class: c"EEUnit".as_ptr(),
                record: c"EeUnitsUnitFields".as_ptr(),
                offset: offset_of!(Unit, unit) as u64,
            },
            EeRecordBase {
                class: c"EEComplexUnit".as_ptr(),
                record: c"EeUnitsComplexUnitFields".as_ptr(),
                offset: offset_of!(Unit, complex) as u64,
            },
            EeRecordBase {
                class: c"EEServer".as_ptr(),
                record: c"EeServerFields".as_ptr(),
                offset: offset_of!(ee_sim::world::heads::ServerHead, fields) as u64,
            },
        ];
        assert!(
            ee_world_record_bases_check(bases.as_ptr(), bases.len()),
            "EE-WORLD-LAYOUT: a record base is not where its Rust head puts it"
        );
        let model_at = offset_of!(Unit, physical_model);
        *out = EeWorldLayout {
            size: size_of::<EeWorldLayout>() as u64,
            complex_location: (model_at + offset_of!(UnitPhysicalModel, location)) as u64,
            complex_goal_queues: offset_of!(Unit, goal_queues) as u64,
            complex_waypoints: offset_of!(Unit, waypoints) as u64,
            complex_scale: (model_at + offset_of!(UnitPhysicalModel, scale)) as u64,
            complex_frame: (model_at + offset_of!(UnitPhysicalModel, frame)) as u64,
            ..Default::default()
        };
    }

    /// Kept out of line for `tools/harness/human/human.py` (`EEPointUnitOrTile`).
    ///
    /// # Safety
    /// Pointers must refer to valid `GE2DPoint`, `EETile*`, and `GE3DPoint` storage.
    #[cfg_attr(
        all(windows, target_arch = "x86_64"),
        export_name = "?EEPointUnitOrTile@@YA_NAEBVGE2DPoint@@AEAPEAVEETile@@AEAVGE3DPoint@@_N@Z"
    )]
    #[allow(dead_code)]
    #[inline(never)]
    pub unsafe extern "C" fn ee_point_unit_or_tile_hook(
        in_point: *const c_void,
        out_tile: *mut *mut c_void,
        out_point: *mut c_void,
        in_flag: bool,
    ) -> bool {
        super::super::utilities::ee_gamecpp_point_unit_or_tile(in_point, out_tile, out_point, in_flag)
    }
}

#[cfg(not(test))]
pub(crate) use runtime::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_object_layouts_match_heads() {
        assert_eq!(offset_of!(Unit, rts), offset_of!(ee_sim::world::heads::UnitHead, rts));
        assert_eq!(offset_of!(Unit, unit), offset_of!(ee_sim::world::heads::UnitHead, fields));
        assert_eq!(offset_of!(Unit, complex), offset_of!(ee_sim::world::heads::ComplexUnitHead, fields));
    }
}
