//! `EEComplexUnit.cpp` hosts answered directly in Rust (sim round 4):
//! `ee_units_cu_host`, `ee_units_eu_host`, and `ee_units_dm_host`.
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]
#![cfg_attr(test, allow(unused_imports, dead_code, unused_variables))]

use core::cell::RefCell;
use core::ffi::{c_char, c_long, c_ulong, c_void, CStr};
use core::ptr::{addr_of, null_mut};

use ee_base::fs::cppfile::ee_fs_file_write;
use ee_base::fs::spec::EeFsSpec;
use ee_base::math::types::GeTransformation;
use ee_base::ustring::{ee_ustring_text, EeUStringObj};
use ee_sim::world::layout::layout;

use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::records::{self as rec};
use crate::gamecpp::wstr;

/// `EEOrbital` / `EEWheel` layout (no vtable, 16 bytes, ee/EEGraphicObject.h, ee/EEWheel.h).
#[repr(C)]
#[derive(Clone, Copy)]
struct EeSubPart {
    model: *mut c_void,
    a: f32,
    b: f32,
}

/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    use core::ffi::{c_char, c_ulong, c_void};
    extern "C" {
        pub fn fwrite(ptr: *const c_void, size: usize, nmemb: usize, stream: *mut c_void) -> usize;
        pub fn ee_units_cu_cpp_pool(op: i32, unit: *mut c_void, a: u64, b: i64, c: i64) -> i64;
        pub fn ee_units_eu_cpp_delete(unit: *mut c_void);
        pub fn ee_units_dm_dop(what: i32, d: *mut c_void, a: *mut c_void, b: *mut c_void, c: *mut c_void) -> i64;
        pub fn ee_units_dop_more(what: i32, object: *mut c_void, b: i64, c: i64) -> i64;
        pub fn ee_units_script_action_name(action: u32) -> *const c_char;
        pub fn ee_units_complex_dump(
            part: u32,
            unit: *mut c_void,
            rts: *mut c_void,
            cx: *mut c_void,
            cls: *mut c_void,
            stats: *mut c_void,
            dump_in: *const c_void,
            write: unsafe extern "C" fn(*mut c_void, *const c_char, usize),
            file: *mut c_void,
        );
        pub fn ee_units_gq_get(q: *const c_void, i: usize) -> usize;
        pub fn ee_units_waypoints_at(wp: *const c_void, i: usize) -> *const ee_sim::units::waypoints::EeUnitsWaypoint;
        pub fn ee_screens_aem_collect(
            radius: f32,
            x: f32,
            y: f32,
            player_id: c_ulong,
            list: *mut c_void,
            unit: *mut c_void,
        );
        pub fn ee_path_manager_call_values(
            pm: *mut c_void,
            what: i32,
            h0: u64,
            h1: u64,
            values: *const i64,
            count: usize,
            out: *mut i64,
        ) -> i64;
    }
}

unsafe extern "C" fn dump_write(file: *mut c_void, text: *const c_char, len: usize) {
    #[cfg(not(test))]
    sys::fwrite(text.cast(), 1, len, file);
    #[cfg(test)]
    let _ = (file, text, len);
}

unsafe fn class_name_ptr(cls: usize) -> *const c_char {
    let name_off = layout().class_links as usize
        + core::mem::size_of::<ee_sim::world::unit_class_fields::EeUnitsUnitClassLinks>()
        + core::mem::size_of::<usize>();
    ee_ustring_text((*((cls + name_off) as *const EeUStringObj)).rec)
}

unsafe fn write_fs_str(spec: *mut EeFsSpec, s: &[u8]) {
    let mut written: c_ulong = 0;
    ee_fs_file_write(spec, s.as_ptr().cast(), s.len() as c_ulong, &mut written);
}

thread_local! {
    static CU_LEAKED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// Callback for `EEComplexUnit::sMemoryPool.GetUsed` (called from `ee_units_cu_cpp_pool`).
/// cbindgen:ignore
#[export_name = "ee_units_cu_leaked_push"]
pub extern "C" fn cu_leaked_push(unit: usize) {
    CU_LEAKED.with(|v| v.borrow_mut().push(unit));
}

/// `ee_units_cu_host` (was `EEComplexUnit.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_cu_host"]
#[allow(unused_variables)]
pub unsafe extern "C" fn cu_host(op: i32, unit: *mut c_void, a: u64, b: i64, c: i64, io_f: *mut [f32; 4]) -> i64 {
    use ee_sim::units::cu_body::*;
    use ee_sim::units::cu_cargo::EE_UNITS_CU_CONTACT_ADD_HEAD;
    use ee_sim::units::cu_dump::*;
    use ee_sim::units::cu_life::*;
    use ee_sim::units::cu_misc::*;
    use ee_sim::units::cu_small::*;
    use ee_sim::units::cu_world::*;
    use ee_sim::units::u12a_small::*;
    let u = unit as usize;
    match op {
        EE_UNITS_CU_T_POOL_NEW
        | EE_UNITS_CU_T_NODE_POOL_SET_SIZE
        | EE_UNITS_CU_T_POOL_SET_SIZE
        | EE_UNITS_CU_T_POOL_DUMP_STATS
        | EE_UNITS_CU_T_POOL_RELEASE
        | EE_UNITS_CU_S_LEAKED_GET
        | EE_UNITS_CU_S_POOL_DELETE
        | EE_UNITS_CU_CONTACT_ADD_HEAD
        | EE_UNITS_CU_CONTACTS_CLEAR
        | EE_UNITS_CU_CONTACTS_REMOVE
        | EE_UNITS_CU_RESET_GOAL_QUEUES
        | EE_UNITS_CU_RESIZE_GOAL_QUEUES => {
            #[cfg(not(test))]
            {
                sys::ee_units_cu_cpp_pool(op, unit, a, b, c)
            }
            #[cfg(test)]
            0
        }
        EE_UNITS_CU_T_LEAKED_ZERO_REFERENCES => {
            let leaked_u = CU_LEAKED.with(|v| v.borrow()[b as usize]);
            // RTSUnitReferenceCount: mReferenceCount at offset 0 (no vtable on EEUnit)
            *(leaked_u as *mut c_long) = 0;
            0
        }
        EE_UNITS_CU_S_LEAKED_CLEAR => {
            CU_LEAKED.with(|v| v.borrow_mut().clear());
            0
        }
        EE_UNITS_CU_S_LEAKED_COUNT => CU_LEAKED.with(|v| v.borrow().len() as i64),
        EE_UNITS_CU_S_LEAKED_HEADER => {
            write_fs_str(a as usize as *mut EeFsSpec, b"\n\n**********LEAKED UNITS*********\n\n");
            0
        }
        EE_UNITS_CU_S_LEAKED_LINE => {
            #[cfg(not(test))]
            {
                let lu = CU_LEAKED.with(|v| v.borrow()[b as usize]);
                let cls = rec::un(lu).mUnitClass as usize;
                let cname = CStr::from_ptr(class_name_ptr(cls)).to_string_lossy();
                let r = rec::rts(lu);
                let cx = rec::cx(lu);
                let cmd_type = (*(cx.mCommand as *const u32)) as u32;
                let aname = CStr::from_ptr(sys::ee_units_script_action_name(cmd_type)).to_string_lossy();
                let line = format!(
                    "Leaking Unit: {} at ({},{}). UnitID: {} with action:{}, with {:.6} growth rate\n",
                    cname, r.mTileX, r.mTileY, r.mUnitID, aname, cx.mGrowth
                );
                write_fs_str(a as usize as *mut EeFsSpec, line.as_bytes());
            }
            0
        }
        EE_UNITS_CU_S_INSURANCE_CHAT_LINE => {
            let pl = a as usize;
            let text = CStr::from_ptr(b as usize as *const c_char).to_bytes();
            wstr::add_chat_line(crate::gamecpp::pcolor(pl), b"", text, 5000, 2);
            0
        }
        EE_UNITS_CU_DEBUG_DEAD_CITIZEN => 0,
        EE_UNITS_CU_CANCEL_PATHS => {
            #[cfg(not(test))]
            {
                let pm_rust = *(addr_of!(gobj::gPathManager) as *const *mut c_void);
                let args = [1i64];
                sys::ee_path_manager_call_values(pm_rust, 7, u as u64, 0, args.as_ptr(), 1, null_mut());
            }
            0
        }
        EE_UNITS_CU_UI_UPDATE_JIT => {
            crate::gamecpp::msg_direct::ui_update_jit();
            0
        }
        EE_UNITS_CU_PART_REPLANT => {
            let uid = rec::rts(a as usize).mUnitID;
            let msg = crate::gamecpp::mrecord::new_record(
                ee_sim::message_ids::EEMessageID::kMessageReplantFarms as u8,
                &[crate::gamecpp::mrecord::EeGamecppMrValue {
                    integer: uid as i64,
                    floats: [0.0; 3],
                    is_float: false,
                    string: core::ptr::null(),
                    list: core::ptr::null(),
                    list_count: 0,
                    list_element: 0,
                }],
            );
            crate::gamecpp::net::global().local_input(msg as *mut c_void, 0xff);
            0
        }
        EE_UNITS_CU_NEW_ORBITALS => {
            let n = rec::cx(u).mNumOrbitals as usize;
            let ptr = libc::calloc(n.max(1), core::mem::size_of::<*mut c_void>()) as *mut *mut c_void;
            rec::cx(u).mOrbitals = ptr.cast();
            0
        }
        EE_UNITS_CU_NEW_ORBITAL => {
            let model = a as usize;
            let vec_off = ee_render::gfx::effect_reads::layout().gobj_orbitals as usize;
            let begin = *((model + vec_off) as *const *const *const EeSubPart);
            let src = *(*begin.add(b as usize));
            let copy = Box::into_raw(Box::new(src));
            *(rec::cx(u).mOrbitals as *mut *mut EeSubPart).add(b as usize) = copy;
            0
        }
        EE_UNITS_CU_MODEL_WHEEL_COUNT | EE_UNITS_CU_GRAPHIC_WHEEL_COUNT => {
            let model = a as usize;
            let vec_off =
                ee_render::gfx::effect_reads::layout().gobj_orbitals as usize + 3 * core::mem::size_of::<usize>();
            let ptrs = (model + vec_off) as *const *const *const c_void;
            let (begin, end) = (*ptrs, *ptrs.add(1));
            if begin.is_null() || end <= begin {
                0
            } else {
                end.offset_from(begin) as i64
            }
        }
        EE_UNITS_CU_NEW_WHEELS => {
            let n = rec::cx(u).mNumWheels as usize;
            let ptr = libc::calloc(n.max(1), core::mem::size_of::<*mut c_void>()) as *mut *mut c_void;
            rec::cx(u).mWheels = ptr.cast();
            0
        }
        EE_UNITS_CU_NEW_WHEEL => {
            let model = a as usize;
            let vec_off =
                ee_render::gfx::effect_reads::layout().gobj_orbitals as usize + 3 * core::mem::size_of::<usize>();
            let begin = *((model + vec_off) as *const *const *const EeSubPart);
            let src = *(*begin.add(b as usize));
            let copy = Box::into_raw(Box::new(src));
            *(rec::cx(u).mWheels as *mut *mut EeSubPart).add(b as usize) = copy;
            0
        }
        EE_UNITS_CU_DUMP_PART => {
            #[cfg(not(test))]
            {
                let un = rec::un(u);
                sys::ee_units_complex_dump(
                    b as u32,
                    rec::rts(u) as *const _ as *mut c_void,
                    un as *const _ as *mut c_void,
                    rec::cx(u) as *const _ as *mut c_void,
                    rec::uc(un.mUnitClass as usize) as *const _ as *mut c_void,
                    rec::stats(un.mStats as usize) as *const _ as *mut c_void,
                    c as usize as *const c_void,
                    dump_write,
                    a as usize as *mut c_void,
                );
            }
            0
        }
        EE_UNITS_CU_DUMP_GOAL => {
            #[cfg(not(test))]
            {
                let qvec = (u + layout().complex_goal_queues as usize) as *const *const *const c_void;
                let q = *(*qvec).add(b as usize);
                let goal = sys::ee_units_gq_get(q, c as usize) as *const ee_sim::units::goal_obj::EeUnitsGoalBase;
                crate::gamecpp::unit_ai_host::ee_gamecpp_goal_dump(goal, a as usize as *mut c_void);
            }
            0
        }
        EE_UNITS_CU_DUMP_WAYPOINT => {
            #[cfg(not(test))]
            {
                let wp_ptr = *((u + layout().complex_waypoints as usize) as *const *const c_void);
                let wp = &*sys::ee_units_waypoints_at(wp_ptr, b as usize);
                let line = format!(
                    "OUT OF SYNCH DUMP:  Waypoint[{}]: X:{:.6}, Y:{:.6}, Z:{:.6}\n",
                    b as c_long, wp.location[0] as f64, wp.location[1] as f64, wp.location[2] as f64
                );
                sys::fwrite(line.as_ptr().cast(), 1, line.len(), a as usize as *mut c_void);
            }
            0
        }
        EE_UNITS_CU_DESCRIBE_GOAL => {
            let goal = rec::cx(u).mGoalState as *const ee_sim::units::goal_obj::EeUnitsGoalBase;
            crate::gamecpp::unit_ai_host::ee_gamecpp_goal_debug_line(goal, a as usize as *mut c_void);
            0
        }
        EE_UNITS_CU_COLLECT_EFFECTS => {
            #[cfg(not(test))]
            {
                let loc = &*((u + layout().complex_location as usize) as *const GeTransformation);
                let (x, y) = (loc.m[0][3], loc.m[1][3]);
                if !io_f.is_null() {
                    (*io_f)[0] = x;
                    (*io_f)[1] = y;
                }
                let list = core::ptr::addr_of_mut!(rec::cx(u).mAreaEffects).cast();
                sys::ee_screens_aem_collect(f32::from_bits(b as u32), x, y, c as c_ulong, list, unit);
            }
            0
        }
        EE_UNITS_CU_AFFECTING_KIND => {
            let items = rec::cx(u).mAffectingAreaEffects.mItems;
            let ae = *items.add(b as usize) as usize;
            let ae_fields =
                (ae + core::mem::size_of::<usize>()) as *const ee_sim::tech::area_effect::EeAreaEffectFields;
            let tmpl = (*ae_fields).mTemplate as usize;
            let tmpl_fields =
                (tmpl + core::mem::size_of::<c_long>()) as *const ee_sim::tech::area_effect::EeAreaEffectTemplateFields;
            (*tmpl_fields).mKind as i64
        }
        EE_UNITS_CU_SET_OUT_EFFECT => {
            let items = rec::cx(u).mAffectingAreaEffects.mItems;
            let ae = *items.add(b as usize) as usize;
            let ae_fields =
                (ae + core::mem::size_of::<usize>()) as *const ee_sim::tech::area_effect::EeAreaEffectFields;
            let tmpl = (*ae_fields).mTemplate as usize;
            let links_off = (core::mem::size_of::<c_long>()
                + core::mem::size_of::<ee_sim::tech::area_effect::EeAreaEffectTemplateFields>()
                + core::mem::align_of::<usize>()
                - 1)
                & !(core::mem::align_of::<usize>() - 1);
            // EeAreaEffectTemplateLinks starts with mGraphicEffect: *mut c_void
            let geff = *((tmpl + links_off) as *const *mut c_void);
            *(a as usize as *mut *mut c_void) = geff;
            0
        }
        EE_UNITS_CU_DELETE_ORBITAL => {
            let ptr = *(rec::cx(u).mOrbitals as *const *mut EeSubPart).add(b as usize);
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
            }
            0
        }
        EE_UNITS_CU_DELETE_ORBITALS => {
            let ptr = rec::cx(u).mOrbitals;
            if !ptr.is_null() {
                libc::free(ptr.cast());
            }
            0
        }
        EE_UNITS_CU_DELETE_WHEEL => {
            let ptr = *(rec::cx(u).mWheels as *const *mut EeSubPart).add(b as usize);
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
            }
            0
        }
        EE_UNITS_CU_DELETE_WHEELS => {
            let ptr = rec::cx(u).mWheels;
            if !ptr.is_null() {
                libc::free(ptr.cast());
            }
            0
        }
        EE_UNITS_CU_SCRATCH_ORBITALS_NEW | EE_UNITS_CU_SCRATCH_WHEELS_NEW => {
            if b != 0 {
                libc::calloc(b as usize, core::mem::size_of::<*mut c_void>()) as usize as i64
            } else {
                0
            }
        }
        EE_UNITS_CU_SCRATCH_ORBITAL_NEW => {
            let gobj = a as usize;
            let vec_off = ee_render::gfx::effect_reads::layout().gobj_orbitals as usize;
            let begin = *((gobj + vec_off) as *const *const *const EeSubPart);
            let src = *(*begin.add(b as usize));
            *(c as usize as *mut *mut EeSubPart).add(b as usize) = Box::into_raw(Box::new(src));
            0
        }
        EE_UNITS_CU_SCRATCH_WHEEL_NEW => {
            let gobj = a as usize;
            let vec_off =
                ee_render::gfx::effect_reads::layout().gobj_orbitals as usize + 3 * core::mem::size_of::<usize>();
            let begin = *((gobj + vec_off) as *const *const *const EeSubPart);
            let src = *(*begin.add(b as usize));
            *(c as usize as *mut *mut EeSubPart).add(b as usize) = Box::into_raw(Box::new(src));
            0
        }
        EE_UNITS_CU_SCRATCH_TILES_SHUFFLE => {
            let slice = core::slice::from_raw_parts_mut(a as usize as *mut [c_long; 2], b as usize);
            ee_sim::units::uu_direct::ai_random_shuffle(slice, |lo, hi| {
                crate::gamecpp::app_direct::random_long(lo as c_long, hi as c_long) as i32
            });
            0
        }
        _ => 0,
    }
}

/// `ee_units_eu_host` (was `EEComplexUnit.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_eu_host"]
pub unsafe extern "C" fn eu_host(op: i32, unit: *mut c_void, _a: u64, _b: i64, _c: i64) -> i64 {
    use ee_sim::units::eu_describe::EE_UNITS_EUM_CLASS_NAME;
    use ee_sim::units::eu_more::EE_UNITS_EUM_DELETE;
    match op {
        EE_UNITS_EUM_DELETE => {
            #[cfg(not(test))]
            sys::ee_units_eu_cpp_delete(unit);
            0
        }
        EE_UNITS_EUM_CLASS_NAME => class_name_ptr(rec::un(unit as usize).mUnitClass as usize) as usize as i64,
        _ => 0,
    }
}

/// Rust-owned `EEComplexDoppelganger` (was `EEDoppelganger` + `EeUnitsComplexDopFields`).
#[repr(C)]
struct ComplexDoppelgangerObj {
    base: ee_sim::units::obj_fields::EeUnitsDopFields,
    complex: ee_sim::units::obj_fields::EeUnitsComplexDopFields,
}

/// `ee_units_dm_host` (was `EEComplexUnit.cpp` / `EEDoppelgangerManager`).
/// cbindgen:ignore
#[export_name = "ee_units_dm_host"]
pub unsafe extern "C" fn dm_host(op: i32, a: u64, b: i64, _c: i64) -> i64 {
    use ee_sim::units::dm_body::{
        EE_UNITS_DM_COMPLEX_POOL_DELETE, EE_UNITS_DM_DOPPELGANGER_AT, EE_UNITS_DM_NEW, EE_UNITS_DM_NUM_DOPPELGANGERS,
        EE_UNITS_DM_POOL_DELETE,
    };
    use ee_sim::units::dm_dop::EE_UNITS_DM_DG_DO_RESET;
    use ee_sim::units::dop_calls::EE_UNITS_DC_CLEAR;
    use ee_sim::units::dop_more::EE_UNITS_DOPX_DO_RESET;
    match op {
        EE_UNITS_DM_NUM_DOPPELGANGERS => {
            let dops = crate::gamecpp::map::tile_doppelgangers(a as usize);
            dops.len() as i64
        }
        EE_UNITS_DM_DOPPELGANGER_AT => {
            let dops = crate::gamecpp::map::tile_doppelgangers(a as usize);
            dops[b as usize] as i64
        }
        EE_UNITS_DM_NEW => {
            #[cfg(not(test))]
            {
                let null = core::ptr::null_mut();
                if b != 0 {
                    let mut obj: Box<ComplexDoppelgangerObj> = Box::new(core::mem::zeroed());
                    let ptr = (&mut *obj as *mut ComplexDoppelgangerObj).cast::<c_void>();
                    sys::ee_units_dm_dop(EE_UNITS_DM_DG_DO_RESET, ptr, null, null, null);
                    obj.base.mIsComplex = true;
                    sys::ee_units_dop_more(EE_UNITS_DOPX_DO_RESET, ptr, 0, 0);
                    Box::into_raw(obj) as usize as i64
                } else {
                    let mut obj: Box<ee_sim::units::obj_fields::EeUnitsDopFields> = Box::new(core::mem::zeroed());
                    obj.mIsComplex = false;
                    let ptr = (&mut *obj as *mut ee_sim::units::obj_fields::EeUnitsDopFields).cast::<c_void>();
                    sys::ee_units_dm_dop(EE_UNITS_DM_DG_DO_RESET, ptr, null, null, null);
                    Box::into_raw(obj) as usize as i64
                }
            }
            #[cfg(test)]
            0
        }
        EE_UNITS_DM_COMPLEX_POOL_DELETE => {
            #[cfg(not(test))]
            if a != 0 {
                let ptr = a as usize as *mut ComplexDoppelgangerObj;
                ee_sim::units::dop_calls::ee_units_dop_call(EE_UNITS_DC_CLEAR, ptr.cast(), core::ptr::null_mut(), 0, 0);
                (*ptr).base.mIsComplex = false;
                drop(Box::from_raw(ptr));
            }
            0
        }
        EE_UNITS_DM_POOL_DELETE => {
            #[cfg(not(test))]
            if a != 0 {
                let ptr = a as usize as *mut ee_sim::units::obj_fields::EeUnitsDopFields;
                ee_sim::units::dop_calls::ee_units_dop_call(EE_UNITS_DC_CLEAR, ptr.cast(), core::ptr::null_mut(), 0, 0);
                drop(Box::from_raw(ptr));
            }
            0
        }
        _ => 0,
    }
}
