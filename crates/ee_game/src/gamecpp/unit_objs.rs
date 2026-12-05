//! Pure-Rust ownership of `EEUnit`, `EEComplexUnit`, `EEUnitClass`, `gUnitClassTable`, `UMemoryPool<EEComplexUnit>`,
//! `UList<EEComplexUnit*>::sNodePool`, and `ee_world_layout_fill` (replaces `Empire Earth.cpp` and `EEWorldLayout.cpp`).

#![allow(non_snake_case)]
#![cfg_attr(test, allow(unused_imports, dead_code))]

use core::ffi::{c_char, c_long, c_ulong, c_void};
use core::mem::{align_of, offset_of, size_of};
use core::ptr::{addr_of_mut, null_mut};
use std::alloc::{alloc, dealloc, realloc, Layout};
use std::sync::atomic::{AtomicPtr, Ordering};

use ee_base::math::types::GeTransformation;
use ee_base::record_head::EeRecordBase;
use ee_base::ustring::EeUStringObj;
use ee_base::util::pool::{
    ee_util_list_add_head, ee_util_list_clear, ee_util_list_remove, ee_util_pool_delete, ee_util_pool_dump_stats,
    ee_util_pool_get_used, ee_util_pool_new, ee_util_pool_new_object, ee_util_pool_release, ee_util_pool_set_size,
    EeUtilList, EeUtilListNode, EeUtilPool, EeUtilPoolHost,
};
use ee_base::util::refcount::{ee_ref_kind, EeRefKind};
use ee_sim::records::EeAreaEffectList;
use ee_sim::world::unit_class_fields::{EeUnitsUnitClassFields, EeUnitsUnitClassLinks};
use ee_sim::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};
use ee_sim::world::EeWorldLayout;

use super::global_objects as gobj;

/// MSVC `std::vector<T>` layout (`first`, `last`, `end`).
#[repr(C)]
pub(crate) struct RawVec<T> {
    pub first: *mut T,
    pub last: *mut T,
    pub end: *mut T,
}

impl<T> RawVec<T> {
    pub const fn empty() -> Self {
        Self { first: null_mut(), last: null_mut(), end: null_mut() }
    }

    pub unsafe fn len(&self) -> usize {
        if self.first.is_null() {
            0
        } else {
            self.last.offset_from(self.first) as usize
        }
    }

    pub unsafe fn cap(&self) -> usize {
        if self.first.is_null() {
            0
        } else {
            self.end.offset_from(self.first) as usize
        }
    }

    pub unsafe fn reserve_exact_or_grow(&mut self, needed: usize) {
        let cur_cap = self.cap();
        if needed <= cur_cap {
            return;
        }
        let len = self.len();
        let new_cap = needed.max(cur_cap.saturating_mul(2)).max(4);
        let new_layout = Layout::array::<T>(new_cap).expect("RawVec layout overflow");
        let new_ptr = if self.first.is_null() {
            alloc(new_layout) as *mut T
        } else {
            let old_layout = Layout::array::<T>(cur_cap).expect("RawVec old layout");
            realloc(self.first.cast(), old_layout, new_layout.size()) as *mut T
        };
        assert!(!new_ptr.is_null(), "RawVec allocation failed");
        self.first = new_ptr;
        self.last = new_ptr.add(len);
        self.end = new_ptr.add(new_cap);
    }

    pub unsafe fn free_buffer(&mut self) {
        if !self.first.is_null() {
            let cur_cap = self.cap();
            let layout = Layout::array::<T>(cur_cap).expect("RawVec free layout");
            dealloc(self.first.cast(), layout);
            self.first = null_mut();
            self.last = null_mut();
            self.end = null_mut();
        }
    }
}

/// `UReferenceCounter` layout (`mKind` at +0, `mReferenceCount` at +size_of::<usize>()).
#[repr(C)]
pub(crate) struct EeUReferenceCounter {
    pub kind: usize,
    pub count: c_ulong,
}

/// `GEPhysicalModel` layout (`lle/GEPhysicalModel.h`).
#[repr(C)]
pub(crate) struct EeGePhysicalModel {
    pub location: GeTransformation,
    pub model: *mut c_void,
    pub scale: f32,
    pub frame: c_ulong,
}

impl EeGePhysicalModel {
    fn new() -> Self {
        Self { location: GeTransformation::IDENTITY, model: null_mut(), scale: 1.0, frame: 0 }
    }
}

/// `EEUnit` layout (`RTSUnitReferenceCount`, `EeUnitsRtsUnitFields`, `EeUnitsUnitFields`).
#[repr(C)]
pub(crate) struct EeUnitObj {
    pub reference_count: c_ulong,
    pub rts: EeUnitsRtsUnitFields,
    pub unit: EeUnitsUnitFields,
}

/// `EEComplexUnit` layout (`EEUnit`, `EeUnitsComplexUnitFields`, `mWaypoints`, `mGoalQueues`, `mContacts`,
/// `mPhysicalModel`).
#[repr(C)]
pub(crate) struct EeComplexUnitObj {
    pub unit: EeUnitObj,
    pub complex: EeUnitsComplexUnitFields,
    pub waypoints: *mut c_void,
    pub goal_queues: RawVec<*mut c_void>,
    pub contacts: EeUtilList,
    pub physical_model: EeGePhysicalModel,
}

/// `EEUnitClass` layout (`UReferenceCounter`, `EeUnitsUnitClassFields`, `EeUnitsUnitClassLinks`, `mAIScriptName`,
/// `mName`, `mResearchTechnologies`, `mIsMediaLoaded`).
#[repr(C)]
pub(crate) struct EeUnitClassObj {
    pub rc: EeUReferenceCounter,
    pub fields: EeUnitsUnitClassFields,
    pub links: EeUnitsUnitClassLinks,
    pub ai_script_name: EeUStringObj,
    pub name: EeUStringObj,
    pub research_technologies: RawVec<c_long>,
    pub is_media_loaded: bool,
}

/// cbindgen:ignore
#[cfg(not(test))]
mod runtime {
    use super::*;

    extern "C" {
        fn ee_rts_unit_construct(unit: *mut c_void);
        fn ee_rtsucpp_link_delete(link: usize);
        fn ee_units_eu_more(what: i32, unit: *mut c_void, a: *mut c_void, b: i64, c: i64);
        fn ee_units_unit_call(what: i32, unit: *mut c_void, a: i64, b: i64, c: i64, d: i64) -> i64;
        fn ee_units_store_remove_object(unit: u64);
        fn ee_units_cu_arrays_free(unit: *mut c_void);
        fn ee_units_gq_new(unit: u64) -> *mut c_void;
        fn ee_units_gq_copy(src: *mut c_void) -> *mut c_void;
        fn ee_units_gq_free(q: *mut c_void);
        fn ee_units_uc_class(what: i32, class: *mut c_void, record: *mut c_void, b: i64, model: *mut c_void);
        fn ee_units_uc_call(
            what: i32,
            class: *mut c_void,
            unit: *mut c_void,
            a: u64,
            b: i64,
            c: i64,
            v: *const [f32; 3],
            m: *const [[f32; 4]; 4],
        ) -> i64;
        fn ee_screens_ael_clear(list: *mut c_void);
        fn ee_ge_pm_set_model(slot: *mut *mut c_void, model: *mut c_void);
        fn ee_error_verify(file: *const c_char, line: c_ulong, expr: *const c_char);
        fn ee_world_record_bases_check(bases: *const EeRecordBase, count: usize) -> bool;
        fn ee_units_cu_leaked_push(unit: usize);
    }

    use ee_sim::units::eu_more::{
        EE_UNITS_EUM_DO_CONSTRUCT, EE_UNITS_EUM_DO_CONSTRUCT_COMPLEX, EE_UNITS_EUM_DO_DESTROY, EE_UNITS_EUM_DO_INIT_AT,
    };
    use ee_sim::units::uc_class::EE_UNITS_UC_DO_CONSTRUCT;
    use ee_sim::units::uc_media::EE_UNITS_UC_DO_DESTROY;
    use ee_sim::units::unit_calls::EE_UNITS_VC_FREE_NODE;

    /// In-place `EEUnit::EEUnit`.
    unsafe fn init_unit(u: *mut EeUnitObj) {
        core::ptr::write_bytes(u, 0, 1);
        (*u).reference_count = 1;
        ee_rts_unit_construct(u.cast());
        ee_units_eu_more(EE_UNITS_EUM_DO_CONSTRUCT, u.cast(), null_mut(), 0, 0);
    }

    /// In-place `EEUnit::~EEUnit`.
    unsafe fn drop_unit(u: *mut EeUnitObj) {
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

    /// In-place `EEComplexUnit::EEComplexUnit`.
    unsafe fn init_complex(u: *mut EeComplexUnitObj) {
        init_unit(addr_of_mut!((*u).unit));
        core::ptr::write_bytes(addr_of_mut!((*u).complex), 0, 1);
        (*u).waypoints = Box::into_raw(Box::<ee_sim::units::waypoints::EeUnitsWaypoints>::default()).cast();
        (*u).goal_queues = RawVec::empty();
        (*u).contacts = EeUtilList { head: null_mut(), count: 0 };
        (*u).physical_model = EeGePhysicalModel::new();
        (*u).complex.mAreaEffects = EeAreaEffectList::default();
        (*u).complex.mAffectingAreaEffects = EeAreaEffectList::default();
        ee_units_eu_more(EE_UNITS_EUM_DO_CONSTRUCT_COMPLEX, u.cast(), null_mut(), 0, 0);
    }

    /// In-place `EEComplexUnit::~EEComplexUnit`.
    unsafe fn drop_complex(u: *mut EeComplexUnitObj) {
        ee_units_unit_call(EE_UNITS_VC_FREE_NODE, u.cast(), 0, 0, 0, 0);
        ee_screens_ael_clear(addr_of_mut!((*u).complex.mAffectingAreaEffects).cast());
        ee_screens_ael_clear(addr_of_mut!((*u).complex.mAreaEffects).cast());
        ee_units_cu_arrays_free(u.cast());
        if !(*u).waypoints.is_null() {
            drop(Box::from_raw((*u).waypoints.cast::<ee_sim::units::waypoints::EeUnitsWaypoints>()));
        }
        (*u).waypoints = null_mut();
        // Reverse member destruction order: mPhysicalModel, mContacts, mGoalQueues, EEUnit.
        ee_ge_pm_set_model(addr_of_mut!((*u).physical_model.model), null_mut());
        ee_util_list_clear(addr_of_mut!((*u).contacts), node_pool());
        clear_goal_queues(u);
        (*u).goal_queues.free_buffer();
        drop_unit(addr_of_mut!((*u).unit));
    }

    unsafe fn clear_goal_queues(u: *mut EeComplexUnitObj) {
        let v = &mut (*u).goal_queues;
        let len = v.len();
        for i in 0..len {
            ee_units_gq_free(*v.first.add(i));
        }
        v.last = v.first;
    }

    unsafe fn resize_goal_queues(u: *mut EeComplexUnitObj, new_len: usize) {
        let v = &mut (*u).goal_queues;
        let cur = v.len();
        if new_len < cur {
            for i in new_len..cur {
                ee_units_gq_free(*v.first.add(i));
            }
            v.last = v.first.add(new_len);
        } else if new_len > cur {
            v.reserve_exact_or_grow(new_len);
            let proto = ee_units_gq_new(u as usize as u64);
            for i in cur..new_len {
                *v.first.add(i) = ee_units_gq_copy(proto);
            }
            ee_units_gq_free(proto);
            v.last = v.first.add(new_len);
        }
    }

    // ---- Pool helpers (UMemoryPool<EEComplexUnit> & UList<EEComplexUnit*>::sNodePool)

    const ARR_HDR_ALIGN: usize = 16;

    unsafe fn alloc_array<T>(count: usize, init: unsafe fn(*mut T)) -> *mut c_void {
        let hdr = ARR_HDR_ALIGN.max(align_of::<T>());
        let elem_size = size_of::<T>();
        let total = hdr + elem_size * count;
        let layout = Layout::from_size_align(total, hdr).expect("pool array layout");
        let raw = alloc(layout);
        assert!(!raw.is_null(), "pool array allocation failed");
        *(raw as *mut usize) = count;
        let base = raw.add(hdr) as *mut T;
        for i in 0..count {
            init(base.add(i));
        }
        base.cast()
    }

    unsafe fn free_array<T>(ptr: *mut c_void, drop_fn: unsafe fn(*mut T)) {
        if ptr.is_null() {
            return;
        }
        let hdr = ARR_HDR_ALIGN.max(align_of::<T>());
        let raw = (ptr as *mut u8).sub(hdr);
        let count = *(raw as *const usize);
        let base = ptr as *mut T;
        for i in (0..count).rev() {
            drop_fn(base.add(i));
        }
        let total = hdr + size_of::<T>() * count;
        let layout = Layout::from_size_align(total, hdr).expect("pool array free layout");
        dealloc(raw, layout);
    }

    unsafe extern "C" fn cu_new_array(count: usize) -> *mut c_void {
        alloc_array::<EeComplexUnitObj>(count, init_complex)
    }
    unsafe extern "C" fn cu_delete_array(ptr: *mut c_void) {
        free_array::<EeComplexUnitObj>(ptr, drop_complex)
    }
    unsafe extern "C" fn cu_new_one() -> *mut c_void {
        let layout = Layout::new::<EeComplexUnitObj>();
        let p = alloc(layout) as *mut EeComplexUnitObj;
        assert!(!p.is_null(), "EEComplexUnit alloc failed");
        init_complex(p);
        p.cast()
    }
    unsafe extern "C" fn cu_delete_one(ptr: *mut c_void) {
        if !ptr.is_null() {
            drop_complex(ptr as *mut EeComplexUnitObj);
            dealloc(ptr.cast(), Layout::new::<EeComplexUnitObj>());
        }
    }

    unsafe fn init_list_node(n: *mut EeUtilListNode) {
        (*n).data = null_mut();
        (*n).prev = null_mut();
        (*n).next = null_mut();
    }
    unsafe fn drop_list_node(_n: *mut EeUtilListNode) {}

    unsafe extern "C" fn node_new_array(count: usize) -> *mut c_void {
        alloc_array::<EeUtilListNode>(count, init_list_node)
    }
    unsafe extern "C" fn node_delete_array(ptr: *mut c_void) {
        free_array::<EeUtilListNode>(ptr, drop_list_node)
    }
    unsafe extern "C" fn node_new_one() -> *mut c_void {
        let layout = Layout::new::<EeUtilListNode>();
        let p = alloc(layout) as *mut EeUtilListNode;
        assert!(!p.is_null(), "UListNode alloc failed");
        init_list_node(p);
        p.cast()
    }
    unsafe extern "C" fn node_delete_one(ptr: *mut c_void) {
        if !ptr.is_null() {
            dealloc(ptr.cast(), Layout::new::<EeUtilListNode>());
        }
    }

    static CU_POOL: AtomicPtr<EeUtilPool> = AtomicPtr::new(null_mut());
    static NODE_POOL: AtomicPtr<EeUtilPool> = AtomicPtr::new(null_mut());

    fn cu_pool() -> *mut EeUtilPool {
        let p = CU_POOL.load(Ordering::Acquire);
        if !p.is_null() {
            return p;
        }
        let host = EeUtilPoolHost {
            new_array: cu_new_array,
            delete_array: cu_delete_array,
            new_one: cu_new_one,
            delete_one: cu_delete_one,
        };
        let created = ee_util_pool_new(size_of::<EeComplexUnitObj>(), host);
        match CU_POOL.compare_exchange(null_mut(), created, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => created,
            Err(existing) => {
                unsafe { ee_base::util::pool::ee_util_pool_free(created) };
                existing
            }
        }
    }

    fn node_pool() -> *mut EeUtilPool {
        let p = NODE_POOL.load(Ordering::Acquire);
        if !p.is_null() {
            return p;
        }
        let host = EeUtilPoolHost {
            new_array: node_new_array,
            delete_array: node_delete_array,
            new_one: node_new_one,
            delete_one: node_delete_one,
        };
        let created = ee_util_pool_new(size_of::<EeUtilListNode>(), host);
        match NODE_POOL.compare_exchange(null_mut(), created, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => created,
            Err(existing) => {
                unsafe { ee_base::util::pool::ee_util_pool_free(created) };
                existing
            }
        }
    }

    unsafe extern "C" fn push_leaked(_list: *mut c_void, obj: *mut c_void) {
        ee_units_cu_leaked_push(obj as usize);
    }

    // ---- Public Rust entry points replacing Empire Earth.cpp & EEWorldLayout.cpp

    pub(crate) unsafe fn unit_new() -> u64 {
        let layout = Layout::new::<EeUnitObj>();
        let p = alloc(layout) as *mut EeUnitObj;
        assert!(!p.is_null(), "EEUnit alloc failed");
        init_unit(p);
        p as usize as u64
    }

    pub(crate) unsafe fn unit_create(cls: *mut c_void, x: c_long, y: c_long, player: *mut c_void) -> u64 {
        let u = unit_new() as usize as *mut c_void;
        let xy = ((x as u32) as i64) | (((y as u32) as u64) << 32) as i64;
        ee_units_eu_more(EE_UNITS_EUM_DO_INIT_AT, u, cls, xy, player as usize as i64);
        u as usize as u64
    }

    pub(crate) unsafe fn unit_delete(unit: *mut c_void) {
        if !unit.is_null() {
            drop_unit(unit as *mut EeUnitObj);
            dealloc(unit.cast(), Layout::new::<EeUnitObj>());
        }
    }

    pub(crate) unsafe fn complex_pool_op(op: i32, unit: *mut c_void, a: u64, b: i64, c: i64) -> i64 {
        use ee_sim::units::cu_cargo::EE_UNITS_CU_CONTACT_ADD_HEAD;
        use ee_sim::units::cu_life::*;
        use ee_sim::units::cu_small::*;
        use ee_sim::units::cu_world::*;
        use ee_sim::units::u12a_small::*;
        let u = unit as *mut EeComplexUnitObj;
        match op {
            EE_UNITS_CU_T_POOL_NEW => {
                if b != 0 {
                    cu_new_one() as usize as i64
                } else {
                    ee_util_pool_new_object(cu_pool()) as usize as i64
                }
            }
            EE_UNITS_CU_T_NODE_POOL_SET_SIZE => {
                ee_util_pool_set_size(node_pool(), b as c_ulong, c as c_ulong, 3);
                0
            }
            EE_UNITS_CU_T_NODE_POOL_DUMP_STATS => {
                ee_util_pool_dump_stats(node_pool(), c"UListNode<EEComplexUnit*>".as_ptr(), false);
                0
            }
            EE_UNITS_CU_T_POOL_SET_SIZE => i64::from(ee_util_pool_set_size(cu_pool(), b as c_ulong, c as c_ulong, 1)),
            EE_UNITS_CU_T_POOL_DUMP_STATS => {
                ee_util_pool_dump_stats(cu_pool(), c"EEComplexUnit".as_ptr(), false);
                0
            }
            EE_UNITS_CU_T_POOL_RELEASE => {
                ee_util_pool_release(cu_pool());
                0
            }
            EE_UNITS_CU_S_LEAKED_GET => {
                ee_util_pool_get_used(cu_pool(), null_mut(), push_leaked);
                0
            }
            EE_UNITS_CU_S_POOL_DELETE => {
                ee_util_pool_delete(cu_pool(), unit);
                0
            }
            EE_UNITS_CU_CONTACT_ADD_HEAD => {
                ee_util_list_add_head(addr_of_mut!((*u).contacts), node_pool(), a as usize as *mut c_void);
                0
            }
            EE_UNITS_CU_CONTACTS_CLEAR => {
                ee_util_list_clear(addr_of_mut!((*u).contacts), node_pool());
                0
            }
            EE_UNITS_CU_CONTACTS_REMOVE => {
                ee_util_list_remove(addr_of_mut!((*u).contacts), node_pool(), a as usize as *mut EeUtilListNode);
                0
            }
            EE_UNITS_CU_RESET_GOAL_QUEUES => {
                clear_goal_queues(u);
                0
            }
            EE_UNITS_CU_RESIZE_GOAL_QUEUES => {
                resize_goal_queues(u, b as usize);
                0
            }
            _ => 0,
        }
    }

    unsafe extern "C" fn unit_class_delete(object: *mut c_void) {
        if object.is_null() {
            return;
        }
        let cls = object as *mut EeUnitClassObj;
        ee_units_uc_call(EE_UNITS_UC_DO_DESTROY, object, null_mut(), 0, 0, 0, core::ptr::null(), core::ptr::null());
        (*cls).research_technologies.free_buffer();
        ee_base::ustring::ee_ustring_delete((*cls).name.rec);
        ee_base::ustring::ee_ustring_delete((*cls).ai_script_name.rec);
        dealloc(object.cast(), Layout::new::<EeUnitClassObj>());
    }

    pub(crate) unsafe fn unit_class_new(is_complex: c_long, record: *mut c_void, pm: *mut c_void) -> u64 {
        let layout = Layout::new::<EeUnitClassObj>();
        let cls = alloc(layout) as *mut EeUnitClassObj;
        assert!(!cls.is_null(), "EEUnitClass alloc failed");
        core::ptr::write_bytes(cls, 0, 1);
        (*cls).rc = EeUReferenceCounter { kind: ee_ref_kind(EeRefKind::UnitClass, unit_class_delete), count: 1 };
        (*cls).ai_script_name = EeUStringObj { rec: ee_base::ustring::ee_ustring_new() };
        (*cls).name = EeUStringObj { rec: ee_base::ustring::ee_ustring_new() };
        (*cls).research_technologies = RawVec::empty();
        (*cls).is_media_loaded = false;
        ee_units_uc_class(EE_UNITS_UC_DO_CONSTRUCT, cls.cast(), record, i64::from(is_complex), pm);
        cls as usize as u64
    }

    pub(crate) unsafe fn uc_research_resize(cls: *mut c_void, new_len: usize) {
        let v = &mut (*(cls as *mut EeUnitClassObj)).research_technologies;
        let cur = v.len();
        if new_len < cur {
            v.last = v.first.add(new_len);
        } else if new_len > cur {
            v.reserve_exact_or_grow(new_len);
            core::ptr::write_bytes(v.first.add(cur), 0, new_len - cur);
            v.last = v.first.add(new_len);
        }
    }

    pub(crate) unsafe fn uc_table_assign(new_len: usize) {
        let v = &mut *(addr_of_mut!(gobj::gUnitClassTable) as *mut RawVec<*mut c_void>);
        if new_len == 0 {
            v.last = v.first;
            return;
        }
        v.reserve_exact_or_grow(new_len);
        core::ptr::write_bytes(v.first, 0, new_len);
        v.last = v.first.add(new_len);
    }

    /// Replaces `EEWorldLayout.cpp`'s `ee_world_layout_fill`.
    pub(crate) unsafe fn world_layout_fill(out: *mut EeWorldLayout) {
        let bases = [
            EeRecordBase {
                class: c"EEUnit".as_ptr(),
                record: c"EeUnitsRtsUnitFields".as_ptr(),
                offset: offset_of!(EeUnitObj, rts) as u64,
            },
            EeRecordBase {
                class: c"EEUnit".as_ptr(),
                record: c"EeUnitsUnitFields".as_ptr(),
                offset: offset_of!(EeUnitObj, unit) as u64,
            },
            EeRecordBase {
                class: c"EEComplexUnit".as_ptr(),
                record: c"EeUnitsComplexUnitFields".as_ptr(),
                offset: offset_of!(EeComplexUnitObj, complex) as u64,
            },
            EeRecordBase {
                class: c"EEUnitClass".as_ptr(),
                record: c"EeUnitsUnitClassFields".as_ptr(),
                offset: offset_of!(EeUnitClassObj, fields) as u64,
            },
            EeRecordBase {
                class: c"EEUnitClass".as_ptr(),
                record: c"EeUnitsUnitClassLinks".as_ptr(),
                offset: offset_of!(EeUnitClassObj, links) as u64,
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
        let model_at = offset_of!(EeComplexUnitObj, physical_model);
        *out = EeWorldLayout {
            size: size_of::<EeWorldLayout>() as u64,
            complex_location: (model_at + offset_of!(EeGePhysicalModel, location)) as u64,
            complex_goal_queues: offset_of!(EeComplexUnitObj, goal_queues) as u64,
            complex_waypoints: offset_of!(EeComplexUnitObj, waypoints) as u64,
            complex_contacts_head: (offset_of!(EeComplexUnitObj, contacts) + offset_of!(EeUtilList, head)) as u64,
            complex_contacts_count: (offset_of!(EeComplexUnitObj, contacts) + offset_of!(EeUtilList, count)) as u64,
            contact_node_data: offset_of!(EeUtilListNode, data) as u64,
            contact_node_next: offset_of!(EeUtilListNode, next) as u64,
            complex_scale: (model_at + offset_of!(EeGePhysicalModel, scale)) as u64,
            complex_frame: (model_at + offset_of!(EeGePhysicalModel, frame)) as u64,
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
        assert_eq!(size_of::<RawVec<*mut c_void>>(), 3 * size_of::<*mut c_void>());
        assert_eq!(offset_of!(EeComplexUnitObj, unit), 0);
        assert_eq!(offset_of!(EeUnitObj, rts), offset_of!(ee_sim::world::heads::UnitHead, rts));
        assert_eq!(offset_of!(EeUnitObj, unit), offset_of!(ee_sim::world::heads::UnitHead, fields));
        assert_eq!(offset_of!(EeComplexUnitObj, complex), offset_of!(ee_sim::world::heads::ComplexUnitHead, fields));
        assert_eq!(offset_of!(EeUnitClassObj, fields), offset_of!(ee_sim::world::heads::UnitClassHead, fields));
        assert_eq!(offset_of!(EeUnitClassObj, links), offset_of!(ee_sim::world::heads::UnitClassHead, links));
        assert_eq!(
            offset_of!(EeUnitClassObj, ai_script_name),
            offset_of!(EeUnitClassObj, links) + size_of::<EeUnitsUnitClassLinks>()
        );
        assert!(size_of::<RawVec<*mut c_void>>() <= gobj::EE_GAME_SIZE_gUnitClassTable * gobj::EE_GAME_STORAGE_FACTOR);
    }
}
