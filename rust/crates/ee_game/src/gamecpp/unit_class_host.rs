//! `EEUnitClass.cpp` hosts answered directly in Rust (sim round 4):
//! `ee_units_uc_host`, `ee_units_upgrade_call`, and `EEImprovementHost`.
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]
#![cfg_attr(test, allow(unused_imports, dead_code, unused_variables))]

use core::cell::RefCell;
use core::ffi::{c_long, c_ulong, c_void};
use core::ptr::{addr_of, null_mut};

use ee_base::fs::cppfile::{ee_fs_file_close, ee_fs_file_open, ee_fs_file_read};
use ee_base::fs::spec::EeFsSpec;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeTransformation};
use ee_base::ustring::{
    ee_ustring_assign_text, ee_ustring_length, ee_ustring_text, ee_uwstring_assign, ee_uwstring_delete,
    ee_uwstring_new, EeUStringObj, EeUWideStringObj,
};
use ee_render::ge::cppobj;
use ee_render::ge::modobj::{ee_ge_mod_get, ee_ge_mod_ptr, ee_ge_pm_visible, EeGeModPtr, EeGeModVal, EeGeModel};
use ee_sim::world::layout::layout;

use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::globals as g;
use crate::gamecpp::records::{self as rec};
use crate::gamecpp::{wstr, P};

/// `kFileAccessRead` (lle/FSFile.h).
const FILE_ACCESS_READ: c_ulong = 1;

/// `EEUnitClassUpgrade` layout (no vtable, pure `#[repr(C)]`, ee/EEUnit.h).
/// cbindgen:ignore
#[repr(C)]
#[allow(non_snake_case)]
pub(crate) struct EeUnitClassUpgradeObj {
    pub links: ee_sim::world::stats_fields::EeUnitsUnitClassUpgradeLinks,
    pub fields: ee_sim::world::stats_fields::EeUnitsUnitClassUpgradeFields,
    pub mLevels: [i32; 16],
    pub mTotalCost: c_long,
    pub mName: EeUWideStringObj,
    pub mIsLoadingMedia: bool,
    pub mIsLoadingButtons: bool,
}

#[repr(C)]
struct ImpCtx {
    upgrade: *mut EeUnitClassUpgradeObj,
    file: *mut c_void,
}

/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    use core::ffi::{c_char, c_long, c_ulong, c_void};
    extern "C" {
        pub fn ee_error_verify(file: *const c_char, line: c_ulong, expr: *const c_char);
        pub fn ee_units_uc_cpp_research_resize(cls: *mut c_void, n: usize);
        pub fn ee_units_uc_cpp_table_assign(n: usize);
        pub fn ee_units_uc_cpp_new_class(is_complex: c_long, record: *mut c_void, pm: *mut c_void) -> u64;
        pub fn ee_units_uc_related_slot(cls: *mut c_void, index: i32) -> *mut *mut c_void;
        pub fn ee_units_pm_model(index: i64) -> *mut c_void;
        pub fn ee_units_script_get(name: *const u8, len: usize) -> u64;
        pub fn ee_units_uc_rest(
            op: i32,
            cls: *mut c_void,
            unit: *mut c_void,
            a: u64,
            b: i64,
            c: i64,
            f: *mut [f32; 4],
        ) -> i64;
        pub fn ee_units_improvement(
            op: u32,
            levels: *mut i32,
            total_cost: *mut c_long,
            ctx: *mut c_void,
            host: unsafe extern "C" fn(
                *mut c_void,
                i32,
                u32,
                *mut ee_sim::units::player_save::EeUnitsPlayerSaveIo,
            ) -> i32,
            major: u32,
            minor: u32,
        ) -> c_long;
        pub fn ee_units_improve_change_level_records(
            cls: *mut c_void,
            improvements: *const c_void,
            upgrade: *mut c_void,
            upgrade_cls: *mut c_void,
            proj_cls: *mut c_void,
            levels: *mut i32,
            total_cost: *mut c_long,
            improvement: i32,
            delta: i32,
        );
        pub fn ee_units_save_primitive(
            file: *mut c_void,
            op: i32,
            io: *mut ee_sim::units::player_save::EeUnitsPlayerSaveIo,
        ) -> i32;
        pub fn ee_units_upgrade_media(
            media: *const ee_sim::units::upgrade_media::EeUnitsUpgradeMedia,
            op: i32,
            arg: c_long,
            value: *mut c_void,
        ) -> u64;
        pub fn ee_rts_tile_add_unit(unit: *mut c_void, next: *mut c_void) -> *mut c_void;
        pub fn ee_units_player_virtual(
            refs: *const c_void,
            what: i32,
            target: *mut c_void,
            a: i64,
            b: i64,
            flag: bool,
        ) -> i64;
        pub fn ee_gfx_geffect_get(index: c_ulong) -> *mut c_void;
        pub fn ee_units_unit_create(cls: *mut c_void, x: c_long, y: c_long, player: *mut c_void) -> u64;
        pub fn ee_screens_ae_covers(ae: usize, player: u64, unit: usize, x: f32, y: f32) -> bool;
        pub fn ee_uwstring_load_file(s: *mut c_void, file: *mut c_void) -> i32;
        pub fn ee_uwstring_save_file(s: *const c_void, file: *mut c_void) -> i32;
    }
}

/// Tail members of `EEUnitClass` after `EeUnitsUnitClassLinks` (`mAIScriptName`, `mName`, `mResearchTechnologies`,
/// `mIsMediaLoaded`).
unsafe fn uc_tail(cls: usize) -> usize {
    layout().class_links as usize
        + core::mem::size_of::<ee_sim::world::unit_class_fields::EeUnitsUnitClassLinks>()
        + cls
}

unsafe fn uc_script_name(cls: usize) -> *mut EeUStringObj {
    uc_tail(cls) as *mut EeUStringObj
}

pub(crate) unsafe fn uc_name(cls: usize) -> *mut EeUStringObj {
    (uc_tail(cls) + core::mem::size_of::<usize>()) as *mut EeUStringObj
}

unsafe fn uc_research_vec(cls: usize) -> *const *mut c_long {
    (uc_tail(cls) + 2 * core::mem::size_of::<usize>()) as *const *mut c_long
}

unsafe fn uc_media_loaded(cls: usize) -> *mut bool {
    (uc_tail(cls) + 5 * core::mem::size_of::<usize>()) as *mut bool
}

unsafe fn research_len(cls: usize) -> usize {
    let v = uc_research_vec(cls);
    let (begin, end) = (*v, *v.add(1));
    if begin.is_null() || end <= begin {
        0
    } else {
        end.offset_from(begin) as usize
    }
}

unsafe fn research_at(cls: usize, idx: usize) -> c_long {
    let begin = *uc_research_vec(cls);
    *begin.add(idx)
}

unsafe fn change_level(upg: *mut EeUnitClassUpgradeObj, imp: c_long, delta: c_long) {
    #[cfg(not(test))]
    {
        let cls = (*upg).links.mUnitClass as usize;
        let cls_fields = rec::uc(cls) as *const _ as *mut c_void;
        let cls_links =
            &*((cls + layout().class_links as usize) as *const ee_sim::world::unit_class_fields::EeUnitsUnitClassLinks);
        let proj = cls_links.mProjectileClass as usize;
        let proj_fields = if proj == 0 { null_mut() } else { rec::uc(proj) as *const _ as *mut c_void };
        sys::ee_units_improve_change_level_records(
            cls_fields,
            cls_links.mImprovements.cast(),
            core::ptr::addr_of_mut!((*upg).fields).cast(),
            cls_fields,
            proj_fields,
            (*upg).mLevels.as_mut_ptr(),
            &mut (*upg).mTotalCost,
            imp as i32,
            delta as i32,
        );
    }
    #[cfg(test)]
    let _ = (upg, imp, delta);
}

unsafe extern "C" fn improvement_host(
    ctx: *mut c_void,
    op: i32,
    index: u32,
    io: *mut ee_sim::units::player_save::EeUnitsPlayerSaveIo,
) -> i32 {
    use ee_sim::units::improvement::{
        EE_UNITS_IMPROVEMENT_CHANGE_LEVEL, EE_UNITS_IMPROVEMENT_NAME_LOAD, EE_UNITS_IMPROVEMENT_NAME_SAVE,
    };
    let c = &*(ctx as *const ImpCtx);
    match op {
        EE_UNITS_IMPROVEMENT_CHANGE_LEVEL => {
            change_level(c.upgrade, index as c_long, (*io).i as c_long);
            0
        }
        EE_UNITS_IMPROVEMENT_NAME_LOAD => {
            #[cfg(not(test))]
            {
                sys::ee_uwstring_load_file((*c.upgrade).mName.rec.cast(), c.file)
            }
            #[cfg(test)]
            0
        }
        EE_UNITS_IMPROVEMENT_NAME_SAVE => {
            #[cfg(not(test))]
            {
                sys::ee_uwstring_save_file((*c.upgrade).mName.rec.cast(), c.file)
            }
            #[cfg(test)]
            0
        }
        _ => {
            #[cfg(not(test))]
            {
                sys::ee_units_save_primitive(c.file, op, io)
            }
            #[cfg(test)]
            0
        }
    }
}

pub(crate) unsafe fn upgrade_media(
    upg: *mut EeUnitClassUpgradeObj,
    op: i32,
    arg: c_long,
    player: *mut c_void,
    value: *mut c_void,
) -> u64 {
    #[cfg(not(test))]
    {
        let media = ee_sim::units::upgrade_media::EeUnitsUpgradeMedia {
            slots: core::ptr::addr_of_mut!((*upg).links.mButton).cast(),
            busy: core::ptr::addr_of_mut!((*upg).mIsLoadingMedia),
            fields: core::ptr::addr_of_mut!((*upg).fields),
            upgrade: upg.cast(),
            player,
        };
        sys::ee_units_upgrade_media(&media, op, arg, value)
    }
    #[cfg(test)]
    {
        let _ = (upg, op, arg, player, value);
        0
    }
}

thread_local! {
    static UC_CHAIN: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
}

/// `ee_units_uc_host` (was `EEUnitClass.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_uc_host"]
#[allow(unused_variables)]
pub unsafe extern "C" fn uc_host(
    op: i32,
    cls: *mut c_void,
    unit: *mut c_void,
    a: u64,
    b: i64,
    c: i64,
    io_f: *mut [f32; 4],
) -> i64 {
    use ee_sim::units::uc_anim::EE_UNITS_UC_RESET_GROUP_PANEL;
    use ee_sim::units::uc_body::EE_UNITS_UC_IN_VIEW;
    use ee_sim::units::uc_class::*;
    use ee_sim::units::uc_create::*;
    use ee_sim::units::uc_media::*;
    use ee_sim::units::uc_produce::*;
    use ee_sim::units::uc_rest::*;
    use ee_sim::units::ucg_ground::EE_UNITS_UCG_TILE_ADD;
    use ee_sim::units::ucg_sea::EE_UNITS_UCG_WORLD_LINE;
    use ee_sim::units::ucp_people::{EE_UNITS_UCP_CAN_CONVERT_CAPTURE, EE_UNITS_UCP_REMOVAL_EFFECT};
    use ee_sim::units::ucs_impact::EE_UNITS_UCS_CAPTURE_IMPACT;
    let cls_p = cls as usize;
    let unit_p = unit as usize;
    let f = if io_f.is_null() { [0.0; 4] } else { *io_f };
    match op {
        EE_UNITS_UC_RESEARCH_RESIZE => {
            #[cfg(not(test))]
            sys::ee_units_uc_cpp_research_resize(cls, b as usize);
            0
        }
        EE_UNITS_UC_RESEARCH_SET => {
            let rec = &*(unit as *const ee_data::tables::DbUnitClass);
            let begin = *uc_research_vec(cls_p);
            *begin.add(b as usize) = rec.mAttributes[b as usize] as c_long;
            0
        }
        EE_UNITS_UC_LOS_WARNING => 0,
        EE_UNITS_UC_COPY_SCRIPT_NAME => {
            let rec = &*(unit as *const ee_data::tables::DbUnitClass);
            ee_ustring_assign_text((*uc_script_name(cls_p)).rec, rec.mAIScriptName.as_ptr().cast());
            0
        }
        EE_UNITS_UC_COPY_NAME => {
            let rec = &*(unit as *const ee_data::tables::DbUnitClass);
            ee_ustring_assign_text((*uc_name(cls_p)).rec, rec.mName.as_ptr().cast());
            0
        }
        EE_UNITS_UC_RECORD_TECH_NODE => {
            let rec = &*(unit as *const ee_data::tables::DbUnitClass);
            crate::tech_tree::objects::ee_gamecpp_tech_obj_get(
                addr_of!(gobj::gTechTree) as *mut c_void,
                rec.mTechnology as c_long,
            ) as usize as i64
        }
        EE_UNITS_UC_NUM_RESEARCH | EE_UNITS_UC_RESEARCH_COUNT => research_len(cls_p) as i64,
        EE_UNITS_UC_RESEARCH_TECH_NODE => crate::tech_tree::objects::ee_gamecpp_tech_obj_get(
            addr_of!(gobj::gTechTree) as *mut c_void,
            research_at(cls_p, b as usize),
        ) as usize as i64,
        EE_UNITS_UC_RESEARCH_NODE => crate::tech_tree::objects::ee_gamecpp_tech_obj_get(
            a as usize as *mut c_void,
            research_at(cls_p, b as usize),
        ) as usize as i64,
        EE_UNITS_UC_SCRIPT_NAME_LENGTH => ee_ustring_length((*uc_script_name(cls_p)).rec) as i64,
        EE_UNITS_UC_SET_AI_SCRIPT => {
            #[cfg(not(test))]
            {
                let s = (*uc_script_name(cls_p)).rec;
                let text = ee_ustring_text(s);
                let len = ee_ustring_length(s) as usize;
                let script = sys::ee_units_script_get(text.cast(), len);
                let links = &mut *((cls_p + layout().class_links as usize)
                    as *mut ee_sim::world::unit_class_fields::EeUnitsUnitClassLinks);
                links.mAIScript = script as usize as *mut c_void;
            }
            0
        }
        EE_UNITS_UC_DB_FIND => {
            let out_slot = a as usize as *mut *mut c_void;
            *out_slot = null_mut();
            crate::gamecpp::db_text::ee_gamecpp_db_find_file(
                *addr_of!(g::gDataPath),
                c"db\\dbobjects.dat".as_ptr(),
                out_slot,
            ) as i64
        }
        EE_UNITS_UC_VERIFY => {
            #[cfg(not(test))]
            if b == 0 {
                sys::ee_error_verify(c"EEUnitClass.cpp".as_ptr(), c as c_ulong, c"verify".as_ptr());
            }
            0
        }
        EE_UNITS_UC_DB_LOAD => {
            ee_data::tables::ee_data_objects_clear();
            let file = a as usize as *mut EeFsSpec;
            let rec_size = ee_data::tables::ee_data_object_record_size();
            let mut buf = vec![0u8; rec_size];
            let mut count: u32 = 0;
            let mut read: c_ulong = 0;
            ee_fs_file_open(file, FILE_ACCESS_READ);
            let mut res = ee_fs_file_read(file, (&mut count as *mut u32).cast(), 4, &mut read);
            if res == 0 {
                ee_data::tables::ee_data_objects_begin(count as usize);
                for i in 0..count as usize {
                    res = ee_fs_file_read(file, buf.as_mut_ptr().cast(), rec_size as c_ulong, &mut read);
                    ee_data::tables::ee_data_objects_load(i, buf.as_ptr());
                    if res != 0 {
                        break;
                    }
                }
            }
            ee_fs_file_close(file);
            res as i64
        }
        EE_UNITS_UC_DB_DELETE => {
            #[cfg(not(test))]
            crate::screens::fs_direct::spec_delete(a as usize);
            0
        }
        EE_UNITS_UC_DB_COUNT => ee_data::tables::ee_data_objects_count() as i64,
        EE_UNITS_UC_DB_RECORD => ee_data::tables::ee_data_objects_get(b as usize) as usize as i64,
        EE_UNITS_UC_TABLE_ASSIGN => {
            #[cfg(not(test))]
            sys::ee_units_uc_cpp_table_assign(b as usize);
            0
        }
        EE_UNITS_UC_NEW_CLASS => {
            #[cfg(not(test))]
            {
                let pm = if b >= 0 { sys::ee_units_pm_model(b) } else { null_mut() };
                sys::ee_units_uc_cpp_new_class(c_long::from(b >= 0), a as usize as *mut c_void, pm) as i64
            }
            #[cfg(test)]
            0
        }
        EE_UNITS_UC_REFERENCE_RELATED => {
            #[cfg(not(test))]
            {
                let links = (a as usize + layout().class_links as usize) as *mut c_void;
                let slot = sys::ee_units_uc_related_slot(links, b as i32);
                let target = *slot as usize;
                // UReferenceCounter: vptr (+0), mReferenceCount (+8)
                let rc = (target + core::mem::size_of::<usize>()) as *mut c_long;
                *rc += 1;
            }
            0
        }
        EE_UNITS_UC_DB_CLEAR => {
            ee_data::tables::ee_data_objects_clear();
            0
        }
        EE_UNITS_UC_POPULATION_LIMIT => {
            #[cfg(not(test))]
            {
                let pl = rec::rts(unit_p).mPlayer as u64;
                if let Some(refs) = ee_sim::units::player::refs_of(pl) {
                    sys::ee_units_player_virtual(
                        (&refs as *const ee_sim::units::player::EeUnitsPlayerRefs).cast(),
                        ee_sim::units::player::EE_UNITS_PLAYER_POPULATION_LIMIT,
                        null_mut(),
                        0,
                        0,
                        false,
                    )
                } else {
                    0
                }
            }
            #[cfg(test)]
            0
        }
        EE_UNITS_UC_R_RTS_TILE_ADD | EE_UNITS_UCG_TILE_ADD => {
            #[cfg(not(test))]
            {
                let units_slot = (a as usize + layout().tile_units as usize) as *mut *mut c_void;
                *units_slot = sys::ee_rts_tile_add_unit(b as usize as *mut c_void, *units_slot);
            }
            0
        }
        EE_UNITS_UC_R_UPGRADE_REAPPLY => {
            #[cfg(not(test))]
            {
                let upg = a as usize as *mut EeUnitClassUpgradeObj;
                let mut ctx = ImpCtx { upgrade: upg, file: null_mut() };
                sys::ee_units_improvement(
                    ee_sim::units::improvement::EE_UNITS_IMPROVEMENT_DO_REAPPLY,
                    (*upg).mLevels.as_mut_ptr(),
                    &mut (*upg).mTotalCost,
                    (&mut ctx as *mut ImpCtx).cast(),
                    improvement_host,
                    0,
                    0,
                );
            }
            0
        }
        EE_UNITS_UC_EFFECT_OWNER => {
            let ae =
                (a as usize + core::mem::size_of::<usize>()) as *const ee_sim::tech::area_effect::EeAreaEffectFields;
            (*ae).mUnit as usize as i64
        }
        EE_UNITS_UC_EFFECT_COVERS => {
            #[cfg(not(test))]
            {
                i64::from(sys::ee_screens_ae_covers(a as usize, c as c_ulong as u64, b as usize, f[0], f[1]))
            }
            #[cfg(test)]
            0
        }
        EE_UNITS_UC_GATHER_BEHAVIOR => {
            let beh = ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::UnitBehaviors, 5);
            rec::cx(a as usize).mBehavior = beh.cast();
            0
        }
        EE_UNITS_UC_IN_VIEW => {
            let pm = (unit_p + layout().complex_location as usize) as *const c_void;
            let ortho = crate::gamecpp::render_object::orthographic();
            i64::from(ee_ge_pm_visible(pm, crate::gamecpp::rast::game_viewport(), ortho))
        }
        EE_UNITS_UC_SIMPLE_CREATE => {
            #[cfg(not(test))]
            {
                sys::ee_units_unit_create(cls, b as c_long, c as c_long, a as usize as *mut c_void) as i64
            }
            #[cfg(test)]
            0
        }
        EE_UNITS_UC_CHAIN_RESET => {
            UC_CHAIN.with(|ch| ch.borrow_mut().clear());
            0
        }
        EE_UNITS_UC_TAG_CHAIN => {
            let model = crate::gamecpp::gameops_direct::un_get_model(unit_p, &[], &[]) as usize;
            let anim = rec::cx(unit_p).mAnimation as usize;
            let list = *((model + ee_render::gfx::effect_reads::layout().gobj_tag_points as usize + anim * 8)
                as *const *const ee_render::gfx::tags::EeGfxTagList);
            let tp = *(*list).points.add(c as usize);
            let frame = *((unit_p
                + layout().complex_location as usize
                + core::mem::size_of::<GeTransformation>()
                + core::mem::size_of::<usize>()
                + 4) as *const c_ulong);
            let launch_in = &mut *(b as usize as *mut ee_sim::combat::launch::EeCombatLaunchIn);
            let mut local = [0.0f32; 3];
            crate::gamecpp::unit_gfx::ee_units_gemod_tag_point((*tp).mModel.cast(), (*tp).mIndex, frame, &mut local);
            launch_in.point = local;
            let mut link = (*tp).mModel as usize;
            UC_CHAIN.with(|ch| {
                let mut chain = ch.borrow_mut();
                while link != 0 {
                    let r = cppobj::counted::<EeGeModel>(link);
                    let mats = ee_ge_mod_ptr(r, EeGeModPtr::InternalTransforms) as *const GeTransformation;
                    let step = *mats.add(frame as usize);
                    for row in step.m {
                        chain.extend_from_slice(&row);
                    }
                    launch_in.chain += 1;
                    link = ee_ge_mod_get(r, EeGeModVal::Parent) as usize;
                }
            });
            0
        }
        EE_UNITS_UC_CHAIN_DATA => UC_CHAIN.with(|ch| ch.borrow().as_ptr() as usize as i64),
        EE_UNITS_UC_CHAIN_CAPTURE => {
            UC_CHAIN.with(|ch| {
                let chain = ch.borrow();
                ee_sim::combat::captured::ee_combat_chain_capture(
                    a as u32,
                    b as usize as *const u8,
                    core::mem::size_of::<ee_sim::combat::launch::EeCombatLaunchIn>(),
                    chain.as_ptr(),
                    chain.len(),
                    c as usize as *const u8,
                    core::mem::size_of::<ee_sim::combat::launch::EeCombatLaunchOut>(),
                );
            });
            0
        }
        EE_UNITS_UC_RESET_GROUP_PANEL => {
            #[cfg(not(test))]
            {
                use crate::screens::main_form_fields::EeScreensMainFormObjects as MfObjects;
                let form = crate::screens::ui_objects::main_game_form();
                if !form.is_null() {
                    let main_group = crate::screens::uit_direct::with_rec!(form as P, MainFormObjects, MfObjects, |r| r
                        .mMainGroup) as P;
                    crate::gamecpp::msg_direct::main_group_reset(main_group);
                }
            }
            0
        }
        EE_UNITS_UC_SET_MEDIA_LOADED => {
            *uc_media_loaded(cls_p) = b != 0;
            0
        }
        EE_UNITS_UCG_WORLD_LINE => {
            *(a as usize as *mut Ge3DLine) = rec::g_rts().mLine;
            0
        }
        EE_UNITS_UCS_CAPTURE_IMPACT => {
            let tag = if b != 0 { u32::from_le_bytes(*b"CBWI") } else { u32::from_le_bytes(*b"CBGI") };
            ee_sim::combat::captured::ee_combat_capture(
                tag,
                a as usize as *const u8,
                core::mem::size_of::<ee_sim::combat::impact::EeCombatImpactIn>(),
                c as usize as *const u8,
                core::mem::size_of::<ee_sim::combat::impact::EeCombatImpactOut>(),
            );
            0
        }
        EE_UNITS_UCP_REMOVAL_EFFECT => {
            #[cfg(not(test))]
            {
                let pl = rec::rts(unit_p).mPlayer as usize;
                let tech = (*ee_sim::units::player_objects::objects_of(pl as u64)).mTechnologies;
                let epoch = crate::tech_tree::objects::current_epoch(tech as P) as i32;
                let rules = (*ee_data::ffi::ee_data_rules_game()).rules();
                let idx = (epoch.clamp(0, rules.epochs.len().saturating_sub(1) as i32)) as usize;
                let eff_id = rules.epochs[idx].removal_effects[b as usize] as u32;
                let geff = sys::ee_gfx_geffect_get(eff_id as c_ulong);
                let pt = Ge3DPoint { x: f[0], y: f[1], z: f[2] };
                crate::gamecpp::fx_world::ee_gamecpp_fw_placed(
                    crate::gamecpp::fx_world::current(),
                    &pt,
                    geff,
                    c as usize as *mut u32,
                );
            }
            0
        }
        EE_UNITS_UCP_CAN_CONVERT_CAPTURE => {
            ee_sim::combat::captured::ee_combat_capture(
                u32::from_le_bytes(*b"CBCN"),
                a as usize as *const u8,
                core::mem::size_of::<ee_sim::combat::decide::EeCombatCanConvertIn>(),
                b as usize as *const u8,
                core::mem::size_of::<ee_sim::combat::decide::EeCombatCanConvertOut>(),
            );
            0
        }
        EE_UNITS_UCB_R_VOLCANO_VERIFY => {
            #[cfg(not(test))]
            sys::ee_error_verify(
                c"EEUnitClass.cpp".as_ptr(),
                261,
                c"EECalamityManager::Instance()->FindCalamityClass(keectVolcano, theVolcanoClass)".as_ptr(),
            );
            0
        }
        _ => 0,
    }
}

/// `ee_units_upgrade_call` (was `EEUnitClass.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_upgrade_call"]
pub unsafe extern "C" fn upgrade_call(op: i32, upgrade: *mut c_void, arg: c_long, value: *mut c_void) -> u64 {
    use ee_sim::units::improvement::*;
    use ee_sim::units::upgrade_media::*;
    let upg = upgrade as *mut EeUnitClassUpgradeObj;
    match op {
        0 => upgrade_media(upg, EE_UNITS_UPGRADE_MEDIA_SET, arg, null_mut(), value),
        1 => {
            #[cfg(not(test))]
            {
                let dst = value as *mut EeUnitClassUpgradeObj;
                let mut ctx = ImpCtx { upgrade: dst, file: null_mut() };
                sys::ee_units_improvement(
                    EE_UNITS_IMPROVEMENT_DO_COPY_LEVELS,
                    (*upg).mLevels.as_mut_ptr(),
                    &mut (*upg).mTotalCost,
                    (&mut ctx as *mut ImpCtx).cast(),
                    improvement_host,
                    0,
                    0,
                );
            }
            0
        }
        2 => {
            ee_uwstring_assign((*upg).mName.rec, wstr::state(value as P));
            0
        }
        3 => {
            #[cfg(not(test))]
            {
                let args = core::slice::from_raw_parts(value as *const u64, 3);
                let mut ctx = ImpCtx { upgrade: upg, file: args[0] as usize as *mut c_void };
                sys::ee_units_improvement(
                    EE_UNITS_IMPROVEMENT_DO_UPGRADE_LOAD,
                    (*upg).mLevels.as_mut_ptr(),
                    &mut (*upg).mTotalCost,
                    (&mut ctx as *mut ImpCtx).cast(),
                    improvement_host,
                    args[1] as u32,
                    args[2] as u32,
                ) as u64
            }
            #[cfg(test)]
            0
        }
        4 => {
            #[cfg(not(test))]
            {
                let args = core::slice::from_raw_parts(value as *const u64, 3);
                let mut ctx = ImpCtx { upgrade: upg, file: args[0] as usize as *mut c_void };
                sys::ee_units_improvement(
                    EE_UNITS_IMPROVEMENT_DO_UPGRADE_SAVE,
                    (*upg).mLevels.as_mut_ptr(),
                    &mut (*upg).mTotalCost,
                    (&mut ctx as *mut ImpCtx).cast(),
                    improvement_host,
                    0,
                    0,
                ) as u64
            }
            #[cfg(test)]
            0
        }
        5 => {
            let mut obj = Box::new(EeUnitClassUpgradeObj {
                links: ee_sim::world::stats_fields::EeUnitsUnitClassUpgradeLinks::default(),
                fields: ee_sim::world::stats_fields::EeUnitsUnitClassUpgradeFields::default(),
                mLevels: [1; 16],
                mTotalCost: 0,
                mName: EeUWideStringObj { rec: ee_uwstring_new() },
                mIsLoadingMedia: false,
                mIsLoadingButtons: false,
            });
            obj.links.mUnitClass = value.cast();
            let raw = Box::into_raw(obj);
            #[cfg(not(test))]
            sys::ee_units_uc_rest(
                ee_sim::units::uc_rest::EE_UNITS_UC_DO_R_UPGRADE_INIT,
                null_mut(),
                null_mut(),
                raw as usize as u64,
                0,
                0,
                null_mut(),
            );
            raw as usize as u64
        }
        6 => {
            if !upg.is_null() {
                upgrade_media(upg, EE_UNITS_UPGRADE_MEDIA_DESTROY, 0, null_mut(), null_mut());
                let obj = Box::from_raw(upg);
                ee_uwstring_delete(obj.mName.rec);
            }
            0
        }
        7 => {
            change_level(upg, arg, value as usize as isize as c_long);
            0
        }
        8 => upgrade_media(
            upg,
            arg as i32,
            if arg as i32 == EE_UNITS_UPGRADE_MEDIA_LOAD { 0x7f } else { 0 },
            value,
            null_mut(),
        ),
        _ => 0,
    }
}
