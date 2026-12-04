//! `EEUnitAI.cpp` hosts answered directly in Rust (sim round 3): unit AI script file I/O,
//! goal host (`GoalOp`), group host (`ee_units_group_host`), and unit helper host (`ee_units_uh_host`).
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use core::cell::RefCell;
use core::ffi::{c_long, c_ulong, c_void, CStr};
use core::ptr::{addr_of, null_mut};

use ee_base::fs::cppfile::{ee_fs_file_close, ee_fs_file_get_length, ee_fs_file_open, ee_fs_file_read};
use ee_base::fs::path_obj::{self, EeFsPath};
use ee_base::fs::spec::{EeFsSpec, EeFsString};
use ee_base::ustring::{ee_ustring_init_text, ee_ustring_text, ee_uwstring_append, ee_uwstring_text, EeUWideStringObj};
use ee_render::ge::cppobj;
use ee_sim::combat::goal_attack::EE_COMBAT_G_VERIFY_TARGET;
use ee_sim::combat::goal_dispatch::EE_COMBAT_G_CLASS_NAME;
use ee_sim::units::goal_obj::{ee_units_goal_register_host, EeUnitsGoalBase};
use ee_sim::units::goal_split::*;
use ee_sim::units::group_host::{
    EeUnitsGroupIo, EE_UNITS_GROUP_OP_AREA_EFFECT_RADIUS, EE_UNITS_GROUP_OP_POST_SAVED_GROUP_DO,
};
use ee_sim::units::rust_goal::{
    ee_units_rust_goal, EeUnitsGoalContext, EeUnitsGoalHost, EeUnitsGoalIo, EE_UNITS_GOAL_DEBUG_LINE,
    EE_UNITS_GOAL_DUMP, EE_UNITS_GOAL_HOST_APPEND_CLASS_NAME,
};
use ee_sim::units::script::{
    EE_UNITS_SCRIPT_H_CLOSE, EE_UNITS_SCRIPT_H_DELETE, EE_UNITS_SCRIPT_H_FIND, EE_UNITS_SCRIPT_H_GET_LENGTH,
    EE_UNITS_SCRIPT_H_NAME, EE_UNITS_SCRIPT_H_OPEN, EE_UNITS_SCRIPT_H_READ,
};
use ee_sim::units::uh_body::{EE_UNITS_UH_TILE_DOPPELGANGERS, EE_UNITS_UH_TILE_DOPPELGANGER_UNIT};

use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::globals as g;
use crate::gamecpp::records::{self as rec};
use crate::gamecpp::{wstr, P};
use crate::physics::EePhysicsObject;

/// `IDS_HAS_STARTED_CONSTRUCTING_WONDER` (ee/EEStringIDs.h).
const IDS_HAS_STARTED_CONSTRUCTING_WONDER: i64 = 30478;
/// `kFileAccessRead` (lle/FSFile.h).
const FILE_ACCESS_READ: c_ulong = 1;
/// `keeucwTotal` (ee/EEUnitClassKinds.h).
const WEAPON_TOTAL: c_long = 6;

/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    use core::ffi::{c_char, c_ulong};
    extern "C" {
        pub fn ee_error_verify(file: *const c_char, line: c_ulong, expr: *const c_char);
        pub fn ee_units_uu_targetable(a: u64, cls: u64, b: u64) -> i64;
    }
}

unsafe fn class_name_ptr(cls: usize) -> *const core::ffi::c_char {
    let name_off = ee_sim::world::layout::layout().class_links as usize
        + core::mem::size_of::<ee_sim::world::unit_class_fields::EeUnitsUnitClassLinks>()
        + core::mem::size_of::<usize>();
    ee_ustring_text((*((cls + name_off) as *const ee_base::ustring::EeUStringObj)).rec)
}

thread_local! {
    static SCRIPT_NAME: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// `ee_units_cls_cond_host`: the unit AI script file's read (was `EEUnitAI.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_cls_cond_host"]
pub unsafe extern "C" fn cls_cond_host(op: i32, a: u64, b: u64, c: i64, d: i64, _io: *mut c_void) -> i64 {
    match op {
        EE_UNITS_SCRIPT_H_NAME => {
            let bytes = if a == 0 || b == 0 {
                &[][..]
            } else {
                core::slice::from_raw_parts(a as usize as *const u8, b as usize)
            };
            SCRIPT_NAME.with(|s| {
                let mut v = s.borrow_mut();
                v.clear();
                v.extend_from_slice(bytes);
            });
            0
        }
        EE_UNITS_SCRIPT_H_FIND => SCRIPT_NAME.with(|s| {
            let name = s.borrow();
            let mut full = Vec::with_capacity(16 + name.len() + 5);
            full.extend_from_slice(b"Unit AI Scripts\\");
            full.extend_from_slice(&name);
            full.extend_from_slice(b".tai\0");
            let mut fs_name = EeFsString::blank();
            ee_ustring_init_text(fs_name.us(), full.as_ptr().cast());
            let path = cppobj::counted::<EeFsPath>(*addr_of!(g::gDataPath) as usize);
            let r = path_obj::ee_fs_path_find_file(path, &fs_name, a as usize as *mut *mut EeFsSpec, null_mut()) as i64;
            fs_name.free();
            r
        }),
        EE_UNITS_SCRIPT_H_OPEN => ee_fs_file_open(a as usize as *mut EeFsSpec, FILE_ACCESS_READ) as i64,
        EE_UNITS_SCRIPT_H_GET_LENGTH => {
            ee_fs_file_get_length(a as usize as *const EeFsSpec, b as usize as *mut c_ulong);
            0
        }
        EE_UNITS_SCRIPT_H_READ => {
            ee_fs_file_read(
                a as usize as *mut EeFsSpec,
                b as usize as *mut u8,
                c as c_ulong,
                d as usize as *mut c_ulong,
            );
            0
        }
        EE_UNITS_SCRIPT_H_CLOSE => {
            ee_fs_file_close(a as usize as *mut EeFsSpec);
            0
        }
        EE_UNITS_SCRIPT_H_DELETE => {
            crate::screens::fs_direct::spec_delete(a as usize);
            0
        }
        _ => 0,
    }
}

/// `WonderStartedChat`: notice of another player's wonder in the chat log.
unsafe fn wonder_started_chat(unit: usize, target: usize) {
    let mut fmt = EeUWideStringObj { rec: ee_base::ustring::ee_uwstring_new() };
    let mut name = EeUWideStringObj { rec: ee_base::ustring::ee_uwstring_new() };
    wstr::resource(&mut fmt as *mut _ as P, IDS_HAS_STARTED_CONSTRUCTING_WONDER);
    let target_class = rec::un(target).mUnitClass as P;
    wstr::resource(&mut name as *mut _ as P, rec::uc(target_class).mNameStringID as i64);
    let pl = rec::rts(unit).mPlayer as P;
    let pl_name = ee_uwstring_text((*ee_sim::units::player_objects::names_of(pl as u64)).mName.rec);
    let fmt_ptr = ee_uwstring_text(fmt.rec);
    let name_ptr = ee_uwstring_text(name.rec);
    let mut out = vec![0u8; 512];
    libc::snprintf(out.as_mut_ptr().cast(), out.len(), fmt_ptr, pl_name, name_ptr);
    let len = out.iter().position(|&b| b == 0).unwrap_or(out.len());
    wstr::add_chat_text(&out[..len]);
    fmt.free();
    name.free();
}

/// `GoalOp`: world host for unit goals (was `EEUnitAI.cpp`).
pub extern "C" fn goal_host_op(ctx: *mut c_void, op: i32, a: u64, b: u64, io: *mut EeUnitsGoalIo) -> i64 {
    // SAFETY: live goal context and io arguments from `ee_units_rust_goal`
    unsafe {
        let ctx = ctx as *mut EeUnitsGoalContext;
        match op {
            EE_UNITS_GOAL_HOST_X_HAS_TEXT => i64::from(!ctx.is_null() && !(*ctx).text.is_null()),
            EE_UNITS_GOAL_HOST_X_APPEND_TEXT => {
                let bytes = core::slice::from_raw_parts((*io).text, (*io).len);
                let mut z = Vec::with_capacity(bytes.len() + 1);
                z.extend_from_slice(bytes);
                z.push(0);
                ee_uwstring_append(wstr::state((*ctx).text as usize), z.as_ptr().cast());
                0
            }
            EE_UNITS_GOAL_HOST_X_APPEND_DUMP => {
                let bytes = core::slice::from_raw_parts((*io).text, (*io).len);
                if !bytes.is_empty() && !(*ctx).dump.is_null() {
                    libc::fwrite(bytes.as_ptr().cast(), 1, bytes.len(), (*ctx).dump.cast());
                }
                0
            }
            EE_UNITS_GOAL_HOST_APPEND_CLASS_NAME => {
                let class = rec::un(a as usize).mUnitClass as P;
                ee_uwstring_append(wstr::state((*ctx).text as usize), class_name_ptr(class));
                0
            }
            EE_UNITS_GOAL_HOST_X_RANDOM_CONTINENT => {
                let cm = &*addr_of!(gobj::gContinentManager).cast::<ee_sim::astar::cm::EeAStarCmRecord>();
                let ph = *addr_of!(g::gPhysics) as *const EePhysicsObject;
                let rnd = addr_of!((*ph).random) as usize as u64;
                ee_sim::astar::cm_query::random_continent(cm, 0, rnd) as i64
            }
            EE_UNITS_GOAL_HOST_X_NODE_NEW_CLASS => {
                let data = (*ee_sim::tech::tree_objects::node(a as usize)).mData;
                let ev_id = (*data).mResearchedEvent;
                let ev = ee_sim::scenario::event::ee_scenario_ev_event(ev_id);
                let eff_idx = *(*ev).mEffects;
                let eff = ee_sim::scenario::event::ee_scenario_ev_effect_at(eff_idx as c_ulong);
                (*eff).mNewUnitClass as i64
            }
            EE_UNITS_GOAL_HOST_X_MAIN_GAME_FORM => crate::screens::ui_objects::main_game_form() as usize as i64,
            EE_UNITS_GOAL_HOST_X_REFRESH_GROUP => {
                if let Some(rec) =
                    crate::screens::main_form_fields::record(crate::screens::ui_objects::main_game_form())
                {
                    (*rec).mRefreshGroup = true;
                }
                0
            }
            EE_UNITS_GOAL_HOST_X_WONDER_CHAT => {
                wonder_started_chat(a as usize, b as usize);
                0
            }
            EE_COMBAT_G_VERIFY_TARGET => {
                #[cfg(not(test))]
                {
                    let target = (*io).i[0] as u64;
                    let class = rec::un(target as usize).mUnitClass as u64;
                    if sys::ee_units_uu_targetable(a, class, 0) == 0 {
                        sys::ee_error_verify(
                            c"EEUnitAI.cpp".as_ptr(),
                            729,
                            c"ee_units_uu_targetable(inA, target->GetClass(), 0) != 0".as_ptr(),
                        );
                    }
                    let w = rec::uc(class as P).mWeapon;
                    if !(0..WEAPON_TOTAL).contains(&w) {
                        sys::ee_error_verify(
                            c"EEUnitAI.cpp".as_ptr(),
                            730,
                            c"weapon >= 0 && weapon < keeucwTotal".as_ptr(),
                        );
                    }
                }
                0
            }
            EE_COMBAT_G_CLASS_NAME => {
                let class = rec::un(a as usize).mUnitClass as P;
                if class == 0 {
                    0
                } else {
                    class_name_ptr(class) as usize as i64
                }
            }
            _ => 0,
        }
    }
}

/// Registers [`goal_host_op`] with `ee_sim` (was `EEUnitAI.cpp`'s static `sGoalHostRegistered`).
pub(crate) fn register_goal_host() {
    ee_units_goal_register_host(goal_host_op);
}

/// `EEUGRust::DumpOutOfSynch(FILE*)` (was `EEUnitAI.cpp`).
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_goal_dump(goal: *const EeUnitsGoalBase, file: *mut c_void) {
    let mut ctx = EeUnitsGoalContext { file: null_mut(), text: null_mut(), dump: file };
    let host = EeUnitsGoalHost { context: (&mut ctx as *mut EeUnitsGoalContext).cast(), op: goal_host_op };
    let mut io = EeUnitsGoalIo::default();
    ee_units_rust_goal(EE_UNITS_GOAL_DUMP, (*goal).kind, goal as usize as u64, 0, 0, &mut io, &host);
}

/// `EEUGRust::GetDebugLine(UWideString&)` (was `EEUnitAI.cpp`).
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_goal_debug_line(goal: *const EeUnitsGoalBase, text: *mut c_void) {
    let mut ctx = EeUnitsGoalContext { file: null_mut(), text, dump: null_mut() };
    let host = EeUnitsGoalHost { context: (&mut ctx as *mut EeUnitsGoalContext).cast(), op: goal_host_op };
    let mut io = EeUnitsGoalIo::default();
    ee_units_rust_goal(EE_UNITS_GOAL_DEBUG_LINE, (*goal).kind, goal as usize as u64, 0, 0, &mut io, &host);
}

/// `EEUnitGoal::GetAttackTarget()` (was `EEUnitAI.cpp`).
#[no_mangle]
pub unsafe extern "C" fn ee_gamecpp_goal_attack_target(goal: *const EeUnitsGoalBase) -> *mut c_void {
    ee_sim::combat::goal_attack::ee_combat_attack_of(goal as usize as u64).target as usize as *mut c_void
}

/// `ee_units_group_host` (was `EEUnitAI.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_group_host"]
pub unsafe extern "C" fn group_host(op: i32, _a: u64, _b: u64, c: i64, _d: i64, io: *mut EeUnitsGroupIo) -> i64 {
    match op {
        EE_UNITS_GROUP_OP_POST_SAVED_GROUP_DO => {
            crate::screens::ui_objects::ui_post(0x435, c as c_long as isize as *mut c_void, null_mut());
            0
        }
        EE_UNITS_GROUP_OP_AREA_EFFECT_RADIUS => {
            (*io).f = crate::screens::civ_direct::aem_template_radius(c as usize);
            0
        }
        _ => 0,
    }
}

/// `ee_units_uh_host` (was `EEUnitAI.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_uh_host"]
pub unsafe extern "C" fn uh_host(op: i32, _a: u64, b: u64, c: i64, _d: i64, _f: *mut f32) -> i64 {
    match op {
        EE_UNITS_UH_TILE_DOPPELGANGERS => crate::gamecpp::map::tile_doppelgangers(b as P).len() as i64,
        EE_UNITS_UH_TILE_DOPPELGANGER_UNIT => {
            let d = crate::gamecpp::map::tile_doppelgangers(b as P)[c as usize];
            rec::dop::unit(d) as i64
        }
        _ => 0,
    }
}

/// Unused `CStr` import guard helper for clippy.
#[allow(dead_code)]
fn _cstr_marker(_: &CStr) {}
