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
#[allow(dead_code)]
const WEAPON_TOTAL: c_long = 6;

/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    use core::ffi::{c_char, c_ulong};
    extern "C" {
        pub fn ee_error_verify(file: *const c_char, line: c_ulong, expr: *const c_char);
        pub fn ee_units_uu_targetable(a: u64, cls: u64, b: u64) -> i64;
        pub fn ee_units_ub_body(what: i32, a: u64, b: u64, c: i64, d: i64, e: i64) -> i64;
        pub fn ee_units_ghost_build_walls(args: *const ee_sim::units::ghost_make::EeUnitsGhostWalls);
        pub fn ee_units_sr_search_target(
            unit: u64,
            left: core::ffi::c_long,
            top: core::ffi::c_long,
            right: core::ffi::c_long,
            bottom: core::ffi::c_long,
            x: core::ffi::c_long,
            y: core::ffi::c_long,
            scale: f32,
        ) -> u64;
        pub fn ee_screens_sefm_get(form: *const core::ffi::c_void, slot: u32) -> usize;
        pub fn ee_screens_segr_tab(g: usize) -> usize;
        pub fn ee_screens_seun_get(tab: usize, what: u32) -> i32;
        pub fn ee_screens_aem_find(
            m: *const core::ffi::c_void,
            kind: core::ffi::c_long,
            x: f32,
            y: f32,
            player: c_ulong,
            mode: bool,
            out: *mut core::ffi::c_void,
        ) -> *mut core::ffi::c_void;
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
            #[cfg(not(test))]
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
            #[cfg(not(test))]
            {
                (*io).f = crate::screens::civ_direct::aem_template_radius(c as usize);
            }
            #[cfg(test)]
            let _ = io;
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

// ---- EEFOFindNewTargetNearOldTarget.cpp hosts

/// `ee_units_uu_host_sound_view` (was `EEFOFindNewTargetNearOldTarget.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_uu_host_sound_view"]
pub unsafe extern "C" fn uu_host_sound_view(which: i32, location: *const [f32; 3], out_values: *mut [f32; 4]) -> f32 {
    use ee_sim::units::uu_world::{
        EE_UNITS_UU_SOUND_CAMERA, EE_UNITS_UU_SOUND_CAMERA_POINT, EE_UNITS_UU_SOUND_SEEN, EE_UNITS_UU_SOUND_Y_CLIP,
        EE_UNITS_UU_SOUND_ZOOM,
    };
    match which {
        EE_UNITS_UU_SOUND_SEEN => {
            let loc = *location;
            let x = loc[0].floor() as i32 as c_ulong;
            let y = loc[1].floor() as i32 as c_ulong;
            let map = rec::g_rts().mMap as P;
            let tile = if map == 0 {
                0
            } else {
                let sz = (*crate::gamecpp::map::map_rts(map)).mSize as c_ulong;
                if x < sz && y < sz {
                    crate::gamecpp::map::map_rts_tile(map, (y * sz + x) as i64)
                } else {
                    0
                }
            };
            if tile == 0 {
                return 0.0;
            }
            let pl = crate::gamecpp::gameops_direct::world_current_player(0, &[], &[]) as P;
            let pl_id = (*rec::pl_rts(pl)).mPlayerID;
            let sees_all = (*rec::pl_rts(pl)).mSeesAll;
            let vis = if sees_all {
                2
            } else {
                let words = *((tile + ee_sim::world::layout::layout().tile_visibility as usize) as *const *const u32);
                ((*words.add((pl_id >> 1) as usize) >> ((pl_id & 1) << 4)) & 0xff) as u32
            };
            if vis > 1 {
                1.0
            } else {
                0.0
            }
        }
        EE_UNITS_UU_SOUND_CAMERA_POINT => {
            let out = &mut *out_values;
            let mut pt = ee_base::math::types::Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 };
            let mut dist = 0.0f32;
            crate::gamecpp::utilities::ee_gamecpp_camera_point(
                location.cast(),
                (&mut pt as *mut ee_base::math::types::Ge3DPoint).cast(),
                &mut dist,
            );
            out[0] = pt.x;
            out[1] = pt.y;
            out[2] = pt.z;
            out[3] = dist;
            0.0
        }
        EE_UNITS_UU_SOUND_CAMERA => {
            let t = rec::g_rts().mTransformation;
            let out = &mut *out_values;
            out[0] = t.m[0][3];
            out[1] = t.m[1][3];
            out[2] = t.m[2][3];
            0.0
        }
        EE_UNITS_UU_SOUND_Y_CLIP => (*crate::gamecpp::rast::game_viewport()).y_clipping_plane,
        EE_UNITS_UU_SOUND_ZOOM => (*crate::gamecpp::camera_io::fields()).mZoom,
        _ => 0.0,
    }
}

/// `ee_units_uu_host_world` (was `EEFOFindNewTargetNearOldTarget.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_uu_host_world"]
pub unsafe extern "C" fn uu_host_world(which: i32, a: u64, b: u64, _c: u64, _x: i32, _y: i32, _f: f32) -> u64 {
    match which {
        25 => {
            let slot = (a as usize + ee_sim::world::layout::layout().tile_units as usize) as *mut usize;
            *slot = crate::rts::tile::add_unit_node(b as usize, *slot);
            0
        }
        35 => {
            #[cfg(not(test))]
            {
                let ed = crate::gamecpp::server_direct::form_by_id(35) as *const c_void;
                let tab = sys::ee_screens_segr_tab(sys::ee_screens_sefm_get(
                    ed,
                    crate::screens::editor_form::EE_SCREENS_SEFM_GROUP
                        + crate::screens::editor_ids::EE_SCREENS_SE_EDITOR_TAB_UNITS as u32,
                ));
                sys::ee_screens_seun_get(tab, 2) as c_long as i64 as u64
            }
            #[cfg(test)]
            0
        }
        _ => 0,
    }
}

/// `ee_units_uu_host_set_transformation` (was `EEFOFindNewTargetNearOldTarget.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_uu_host_set_transformation"]
pub unsafe extern "C" fn uu_host_set_transformation(complex: u64, matrix: *const f32) {
    #[cfg(not(test))]
    ee_sim::units::u12a_small::game::ee_units_cu_set_transformation(
        complex as usize as *mut c_void,
        matrix.cast(),
        true,
    );
    #[cfg(test)]
    let _ = (complex, matrix);
}

/// `ee_units_uu_host_units_len` (was `EEFOFindNewTargetNearOldTarget.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_uu_host_units_len"]
pub unsafe extern "C" fn uu_host_units_len(units: *const c_void) -> u32 {
    let ptrs = units as *const *const usize;
    let (begin, end) = (*ptrs, *ptrs.add(1));
    if begin.is_null() || end <= begin {
        0
    } else {
        end.offset_from(begin) as u32
    }
}

/// `ee_units_uu_host_units_get` (was `EEFOFindNewTargetNearOldTarget.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_uu_host_units_get"]
pub unsafe extern "C" fn uu_host_units_get(units: *const c_void, out: *mut u64) {
    let ptrs = units as *const *const usize;
    let (begin, end) = (*ptrs, *ptrs.add(1));
    if !begin.is_null() && end > begin {
        let len = end.offset_from(begin) as usize;
        for i in 0..len {
            *out.add(i) = *begin.add(i) as u64;
        }
    }
}

// ---- EEUnitClass.cpp upgrade lock host

/// `ee_units_upgrade_host` (was `EEUnitClass.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_upgrade_host"]
pub unsafe extern "C" fn upgrade_host(
    op: i32,
    _upgrade: *mut c_void,
    _object: *mut c_void,
    _player: *mut c_void,
) -> c_long {
    use ee_sim::units::upgrade_media::{
        EE_UNITS_UPGRADE_OP_DATABASE_ENTER, EE_UNITS_UPGRADE_OP_DATABASE_LEAVE, EE_UNITS_UPGRADE_OP_UPGRADE_ENTER,
        EE_UNITS_UPGRADE_OP_UPGRADE_LEAVE,
    };
    static DB_LOCK: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    static UPG_LOCK: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let lock = |cell: &std::sync::OnceLock<usize>| {
        *cell.get_or_init(|| ee_base::ts::ee_ts_section_new() as usize) as *const ee_base::ts::EeTsSection
    };
    match op {
        EE_UNITS_UPGRADE_OP_DATABASE_ENTER => ee_base::ts::ee_ts_section_enter(lock(&DB_LOCK)),
        EE_UNITS_UPGRADE_OP_DATABASE_LEAVE => ee_base::ts::ee_ts_section_leave(lock(&DB_LOCK)),
        EE_UNITS_UPGRADE_OP_UPGRADE_ENTER => ee_base::ts::ee_ts_section_enter(lock(&UPG_LOCK)),
        EE_UNITS_UPGRADE_OP_UPGRADE_LEAVE => ee_base::ts::ee_ts_section_leave(lock(&UPG_LOCK)),
        _ => {}
    }
    0
}

// ---- EEComplexUnit.cpp hosts

/// `ee_units_dop_host` (was `EEComplexUnit.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_dop_host"]
pub unsafe extern "C" fn dop_host(op: i32, unit: *mut c_void, _a: u64, b: i64, _c: i64) -> i64 {
    if op == ee_sim::units::dop_repair::EE_UNITS_DOP_ADD_WONDER {
        let pl = rec::rts(unit as usize).mPlayer as P;
        crate::gamecpp::gameops_direct::pl_add_wonder(pl, &[unit as usize as i64, i64::from(b != 0)], &[]);
    }
    0
}

/// `ee_rtsucpp_dummy_head`, `_head_first_slot`, `_link_new`, `_link_delete` (was `EEComplexUnit.cpp`).
/// cbindgen:ignore
#[export_name = "ee_rtsucpp_dummy_head"]
pub unsafe extern "C" fn rtsucpp_dummy_head(link: *mut c_void) -> *mut c_void {
    let head = rec::g_world() + ee_sim::world::layout::layout().world_units_first as usize;
    if link as usize == head {
        link
    } else {
        null_mut()
    }
}

/// cbindgen:ignore
#[export_name = "ee_rtsucpp_head_first_slot"]
pub unsafe extern "C" fn rtsucpp_head_first_slot(head: *mut c_void) -> *mut *mut c_void {
    head as *mut *mut c_void
}

#[repr(C)]
struct RtsUnitLink {
    unit: *mut c_void,
    next: *mut c_void,
}

/// cbindgen:ignore
#[export_name = "ee_rtsucpp_link_new"]
pub extern "C" fn rtsucpp_link_new() -> *mut c_void {
    Box::into_raw(Box::new(RtsUnitLink { unit: null_mut(), next: null_mut() })).cast()
}

/// cbindgen:ignore
#[export_name = "ee_rtsucpp_link_delete"]
pub unsafe extern "C" fn rtsucpp_link_delete(link: *mut c_void) {
    if !link.is_null() {
        drop(Box::from_raw(link as *mut RtsUnitLink));
    }
}

/// Scratch state for `ee_units_ub_host` (was `EEFOFindNewTargetNearOldTarget.cpp`).
#[derive(Default)]
struct UbScratch {
    cost: c_ulong,
    attr: [c_ulong; 2],
    string_id: c_long,
    category: Vec<u8>,
    attribute: Vec<u8>,
    area: [c_long; 4], // [bottom, left, right, top]
    format: Vec<u8>,
    message: Vec<u8>,
    name: Vec<u8>,
    upgrades: Vec<u32>,
    units: Vec<u64>,
    tiles: Vec<[i32; 2]>,
    corners: Vec<c_long>,
}

thread_local! {
    static UB_SCRATCH: RefCell<UbScratch> = RefCell::new(UbScratch::default());
}

unsafe fn res_string_bytes(id: c_long) -> Option<Vec<u8>> {
    let s = wstr::WStr::new();
    let ok = wstr::resource(s.0, id as i64) == 0;
    let bytes = if ok {
        let p = ee_uwstring_text((*(s.0 as *const EeUWideStringObj)).rec);
        if p.is_null() {
            Vec::new()
        } else {
            CStr::from_ptr(p).to_bytes().to_vec()
        }
    } else {
        Vec::new()
    };
    ok.then_some(bytes)
}

/// `ee_units_ub_host` (was `EEFOFindNewTargetNearOldTarget.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_ub_host"]
#[allow(unused_variables, unused_mut)]
pub unsafe extern "C" fn ub_host(op: i32, a: u64, b: u64, c: i64, d: i64, e: i64, io_f: *mut [f32; 4]) -> i64 {
    use ee_sim::units::uu_body::*;
    let player_civ =
        |pl: u64| -> usize { pl as usize + core::mem::offset_of!(ee_sim::world::heads::PlayerHead, civilization) };
    match op {
        EE_UNITS_UB_HAS_UPGRADE => {
            #[cfg(not(test))]
            {
                sys::ee_units_ub_body(EE_UNITS_UB_DO_HAS_CIVILIZATION_UPGRADE, player_civ(a) as u64, 0, c, 0, 0)
            }
            #[cfg(test)]
            0
        }
        EE_UNITS_UB_AVAILABLE_POINTS => crate::civilization::fields(player_civ(a) as P).mAvailablePoints as i64,
        EE_UNITS_UB_CAN_AFFORD => {
            let mut cost: c_ulong = 0;
            let ok = crate::civilization::ee_gamecpp_civ_can_afford(player_civ(a) as *mut c_void, c as u32, &mut cost);
            UB_SCRATCH.with(|s| s.borrow_mut().cost = cost);
            i64::from(ok)
        }
        EE_UNITS_UB_SET_POINTS_AND_MAX => {
            let cost = UB_SCRATCH.with(|s| s.borrow().cost);
            let f = crate::civilization::fields(player_civ(a) as P);
            let max = f.mMaxPoints.wrapping_add(cost as u32);
            f.mAvailablePoints = max;
            f.mMaxPoints = max;
            0
        }
        EE_UNITS_UB_BUY => {
            let pid = (*rec::pl_rts(a as usize)).mPlayerID as c_long;
            crate::civilization::ee_gamecpp_civ_buy(player_civ(a) as *mut c_void, c as u32, pid, true);
            0
        }
        EE_UNITS_UB_SET_POINTS => {
            crate::civilization::fields(player_civ(a) as P).mAvailablePoints = c as u32;
            0
        }
        EE_UNITS_UB_NO_TARGET_TRACE => 0,
        EE_UNITS_UB_AREA_TOP => {
            UB_SCRATCH.with(|s| s.borrow_mut().area[3] = c as c_long);
            0
        }
        EE_UNITS_UB_AREA_BOTTOM => {
            UB_SCRATCH.with(|s| s.borrow_mut().area[0] = c as c_long);
            0
        }
        EE_UNITS_UB_AREA_LEFT => {
            UB_SCRATCH.with(|s| s.borrow_mut().area[1] = c as c_long);
            0
        }
        EE_UNITS_UB_AREA_RIGHT => {
            UB_SCRATCH.with(|s| s.borrow_mut().area[2] = c as c_long);
            0
        }
        EE_UNITS_UB_SUM_OTHERS_INFLUENCE => {
            let area = UB_SCRATCH.with(|s| s.borrow().area);
            let tbl_ptr = rec::g_fields().mInfluenceTable as *const usize;
            let rust_tbl = *tbl_ptr as *const ee_sim::cp::influence::EeCpInfluence;
            let region_size = *(tbl_ptr.add(1) as *const c_long);
            let rect = ee_sim::cp::influence::EeCpRect {
                left: (area[1] / region_size) as i32,
                top: (area[3] / region_size) as i32,
                right: (area[2] / region_size) as i32,
                bottom: (area[0] / region_size) as i32,
            };
            ee_sim::cp::ffi::ee_cp_influence_sum(rust_tbl, 1, c as u32, rect) as i64
        }
        EE_UNITS_UB_SEARCH_TARGET => {
            #[cfg(not(test))]
            {
                let area = UB_SCRATCH.with(|s| s.borrow().area);
                sys::ee_units_sr_search_target(
                    a,
                    area[1],
                    area[3],
                    area[2],
                    area[0],
                    c as c_long,
                    d as c_long,
                    f32::from_bits(e as u32),
                ) as i64
            }
            #[cfg(test)]
            0
        }
        EE_UNITS_UB_SPLIT_ATTRIBUTE => {
            let mut cat: c_ulong = 0;
            let mut idx: c_ulong = 0;
            #[cfg(not(test))]
            crate::screens::civ_manager_ffi::ee_screens_civm_split(c as u32, &mut cat, &mut idx);
            UB_SCRATCH.with(|s| {
                let mut b = s.borrow_mut();
                b.attr[0] = cat;
                b.attr[1] = idx;
            });
            0
        }
        EE_UNITS_UB_LOOKUP_LEVEL => {
            let upg = c as u32;
            let f = &mut *io_f;
            i64::from(ee_sim::tech::civ::ee_tech_civ_category_level(upg >> 16, upg & 0xffff, &mut f[0], &mut f[1]))
        }
        EE_UNITS_UB_CATEGORY_NAME_ID => {
            let cat = UB_SCRATCH.with(|s| s.borrow().attr[0] as u32);
            let mut sid: c_long = 0;
            #[cfg(not(test))]
            let ok = crate::screens::civ_manager_ffi::ee_screens_civm_category_name_id(cat, &mut sid);
            #[cfg(test)]
            let ok = {
                let _ = cat;
                false
            };
            UB_SCRATCH.with(|s| s.borrow_mut().string_id = sid);
            i64::from(ok)
        }
        EE_UNITS_UB_CATEGORY_STRING => {
            let sid = UB_SCRATCH.with(|s| s.borrow().string_id);
            if let Some(bytes) = res_string_bytes(sid) {
                UB_SCRATCH.with(|s| s.borrow_mut().category = bytes);
                1
            } else {
                0
            }
        }
        EE_UNITS_UB_LEVEL_NAME_ID => {
            let lvl = UB_SCRATCH.with(|s| s.borrow().attr[1] as u32);
            let sid = ee_sim::tech::civ::ee_tech_civ_level_name_id(lvl) as c_long;
            UB_SCRATCH.with(|s| s.borrow_mut().string_id = sid);
            0
        }
        EE_UNITS_UB_ATTRIBUTE_STRING => {
            let sid = UB_SCRATCH.with(|s| s.borrow().string_id);
            if let Some(bytes) = res_string_bytes(sid) {
                UB_SCRATCH.with(|s| s.borrow_mut().attribute = bytes);
                1
            } else {
                0
            }
        }
        EE_UNITS_UB_IS_POWER_LEVEL => {
            let lvl = UB_SCRATCH.with(|s| s.borrow().attr[1] as u32);
            i64::from(ee_sim::tech::civ::ee_tech_civ_is_power_level(lvl))
        }
        EE_UNITS_UB_LEVEL_TEXT => {
            let text = UB_SCRATCH.with(|s| {
                let b = s.borrow();
                let mut v = Vec::with_capacity(b.category.len() + b.attribute.len() + 24);
                v.extend_from_slice(&b.category);
                v.extend_from_slice(b": ");
                v.extend_from_slice(&b.attribute);
                v.extend_from_slice(format!(" {}%\0", c as c_long).as_bytes());
                v
            });
            ee_base::ustring::ee_uwstring_assign_text(
                (*(a as usize as *mut EeUWideStringObj)).rec,
                text.as_ptr().cast(),
            );
            0
        }
        EE_UNITS_UB_POWER_TEXT => {
            let text = UB_SCRATCH.with(|s| {
                let b = s.borrow();
                let mut v = b.attribute.clone();
                v.push(0);
                v
            });
            ee_base::ustring::ee_uwstring_assign_text(
                (*(a as usize as *mut EeUWideStringObj)).rec,
                text.as_ptr().cast(),
            );
            0
        }
        EE_UNITS_UB_STRINGS_RESET => {
            UB_SCRATCH.with(|s| {
                let mut b = s.borrow_mut();
                b.format.clear();
                b.message.clear();
                b.name.clear();
            });
            0
        }
        EE_UNITS_UB_POWER_NAME => {
            let sid = (c as c_ulong as c_long).wrapping_add(32780); // IDS_CIV_POWER_BASE
            if let Some(bytes) = res_string_bytes(sid) {
                UB_SCRATCH.with(|s| s.borrow_mut().name = bytes);
            }
            0
        }
        EE_UNITS_UB_UPGRADES_COPY => {
            let pl = rec::rts(a as usize).mPlayer as u64;
            let items = crate::civilization::fields(player_civ(pl) as P).mPurchasedUpgrades.as_slice().to_vec();
            UB_SCRATCH.with(|s| s.borrow_mut().upgrades = items);
            0
        }
        EE_UNITS_UB_UPGRADES_SHUFFLE => {
            let mut items = UB_SCRATCH.with(|s| core::mem::take(&mut s.borrow_mut().upgrades));
            ee_sim::units::uu_direct::ai_random_shuffle(&mut items, |lo, hi| {
                crate::gamecpp::app_direct::random_long(lo as c_long, hi as c_long) as i32
            });
            UB_SCRATCH.with(|s| s.borrow_mut().upgrades = items);
            0
        }
        EE_UNITS_UB_UPGRADES_COUNT => UB_SCRATCH.with(|s| s.borrow().upgrades.len() as i64),
        EE_UNITS_UB_UPGRADE_AT => UB_SCRATCH.with(|s| s.borrow().upgrades[c as usize] as i64),
        EE_UNITS_UB_UPGRADE_NAME => {
            #[cfg(not(test))]
            {
                let tmp = wstr::WStr::new();
                let ok = sys::ee_units_ub_body(EE_UNITS_UB_DO_UPGRADE_TEXT, 0, tmp.0 as u64, c, 0, 0);
                let bytes = wstr::bytes(tmp.0);
                UB_SCRATCH.with(|s| s.borrow_mut().name = bytes);
                ok
            }
            #[cfg(test)]
            0
        }
        EE_UNITS_UB_ADAPTATION_FORMAT => {
            if let Some(bytes) = res_string_bytes(32900) {
                // IDS_ACQUIRED_THROUGH_ADAPTATION
                UB_SCRATCH.with(|s| s.borrow_mut().format = bytes);
            }
            0
        }
        EE_UNITS_UB_ADAPTATION_MESSAGE => {
            UB_SCRATCH.with(|s| {
                let mut b = s.borrow_mut();
                let msg = if let Some(pos) = b.format.windows(2).position(|w| w == b"%s") {
                    let mut out = Vec::with_capacity(b.format.len() + b.name.len());
                    out.extend_from_slice(&b.format[..pos]);
                    out.extend_from_slice(&b.name);
                    out.extend_from_slice(&b.format[pos + 2..]);
                    out
                } else {
                    b.format.clone()
                };
                b.message = msg;
            });
            0
        }
        EE_UNITS_UB_ADAPTATION_CHAT => {
            let pl = rec::rts(a as usize).mPlayer as P;
            let msg = UB_SCRATCH.with(|s| s.borrow().message.clone());
            wstr::add_chat_line(
                crate::gamecpp::pcolor(pl),
                &wstr::bytes(crate::gamecpp::player_name(pl)),
                &msg,
                wstr::chat_time().wrapping_mul(2),
                0,
            );
            0
        }
        EE_UNITS_UB_REPLANT_FARMS => {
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
        EE_UNITS_UB_UNITS_OF_TYPE => {
            #[cfg(not(test))]
            {
                let pid = (*rec::pl_rts(a as usize)).mPlayerID as i32;
                let mut units = UB_SCRATCH.with(|s| core::mem::take(&mut s.borrow_mut().units));
                let n = ee_sim::units::uu_ffi::player_units_of_type(c as i32, pid, &mut units);
                UB_SCRATCH.with(|s| s.borrow_mut().units = units);
                i64::from(n)
            }
            #[cfg(test)]
            0
        }
        EE_UNITS_UB_LIST_UNIT => UB_SCRATCH.with(|s| s.borrow().units[c as usize] as i64),
        EE_UNITS_UB_UNIT_TILES => {
            #[cfg(not(test))]
            {
                let mut tiles = UB_SCRATCH.with(|s| core::mem::take(&mut s.borrow_mut().tiles));
                ee_sim::units::uu_ffi::unit_tiles(1, a, &mut tiles);
                UB_SCRATCH.with(|s| s.borrow_mut().tiles = tiles);
            }
            0
        }
        EE_UNITS_UB_UNITS_ON_TILES => {
            #[cfg(not(test))]
            {
                let (tiles, mut units) = UB_SCRATCH.with(|s| {
                    let mut b = s.borrow_mut();
                    (b.tiles.clone(), core::mem::take(&mut b.units))
                });
                ee_sim::units::uu_ffi::units_on(&tiles, &mut units);
                UB_SCRATCH.with(|s| s.borrow_mut().units = units);
            }
            0
        }
        EE_UNITS_UB_LIST_SIZE => UB_SCRATCH.with(|s| s.borrow().units.len() as i64),
        EE_UNITS_UB_LISTS_CLEAR => {
            UB_SCRATCH.with(|s| {
                let mut b = s.borrow_mut();
                b.units.clear();
                b.tiles.clear();
            });
            0
        }
        EE_UNITS_UB_BUILD_WALL_GHOSTS => {
            #[cfg(not(test))]
            {
                let corners = UB_SCRATCH.with(|s| s.borrow().corners.clone());
                let corners_hdr: [*const c_long; 3] =
                    [corners.as_ptr(), corners.as_ptr().add(corners.len()), corners.as_ptr().add(corners.capacity())];
                let args = ee_sim::units::ghost_make::EeUnitsGhostWalls {
                    tiles: a as usize as *const c_void,
                    corners: corners_hdr.as_ptr().cast(),
                    technology: c,
                    player: b as usize as *mut c_void,
                    rotation: 0.0,
                };
                sys::ee_units_ghost_build_walls(&args);
            }
            0
        }
        EE_UNITS_UB_CORNERS_CLEAR => {
            UB_SCRATCH.with(|s| s.borrow_mut().corners.clear());
            0
        }
        EE_UNITS_UB_PICK_WALL_PIECES => {
            // the corner of every wall tile of the previewed line: a as the caller's std::vector<EETileCoordinate>
            let len = if a == 0 {
                0
            } else {
                // SAFETY: the vector's header (begin, end, capacity)
                unsafe {
                    let begin = *(a as *const usize);
                    let end = *((a as *const usize).add(1));
                    end.saturating_sub(begin) / core::mem::size_of::<[i32; 2]>()
                }
            };
            let mut corners = UB_SCRATCH.with(|s| core::mem::take(&mut s.borrow_mut().corners));
            corners.resize(len, 0);
            // SAFETY: the caller's tile vector, the live world map and the corner array `len` long
            ee_sim::units::uu_ffi::ee_units_uu_pick_wall_pieces(
                rec::g_rts().mMap as usize as u64,
                a as *const c_void,
                corners.as_mut_ptr(),
            );
            UB_SCRATCH.with(|s| s.borrow_mut().corners = corners);
            0
        }
        _ => 0,
    }
}

/// `ee_units_ghost_host` (was `EEComplexUnit.cpp`).
/// cbindgen:ignore
#[export_name = "ee_units_ghost_host"]
pub unsafe extern "C" fn ghost_host(op: i32, ghost: *mut c_void, a: u64, b: i64, c: i64) -> i64 {
    use ee_sim::units::ghost_body::*;
    use ee_sim::units::ghost_make::EE_UNITS_GHOST_NEW;
    use ee_sim::units::ghost_more::{EE_UNITS_GHOST_M_CLASS_NAME, EE_UNITS_GHOST_M_START_FRAME};
    let g_fields = || &*(ghost as *const ee_sim::units::obj_fields::EeUnitsGhostFields);
    let ghost_model = || -> usize {
        let gf = g_fields();
        let pl = gf.mPlayer as usize as u64;
        let cls = gf.mUnitClass as usize;
        let ut = (*rec::uc_fields(cls)).mUnitType as usize;
        let upg = ee_sim::units::player_upgrades::at(pl, ut);
        (*(upg as *const ee_sim::world::stats_fields::EeUnitsUnitClassUpgradeLinks)).mModel as usize
    };
    match op {
        EE_UNITS_GHOST_HAS_AREA_EFFECT_3 => {
            #[cfg(not(test))]
            {
                let pid = (*rec::pl_rts(g_fields().mPlayer as usize)).mPlayerID;
                i64::from(
                    !sys::ee_screens_aem_find(
                        addr_of!(gobj::gAEManager).cast(),
                        3,
                        (b as c_long) as f32,
                        (c as c_long) as f32,
                        pid,
                        true,
                        null_mut(),
                    )
                    .is_null(),
                )
            }
            #[cfg(test)]
            0
        }
        EE_UNITS_GHOST_VIEW_CONTAINS => {
            let r = (*crate::gamecpp::rast::game_viewport()).view_rectangle;
            let pt = *(a as usize as *const ee_base::math::types::Ge2DPoint);
            i64::from(pt.x >= r.left && pt.x <= r.right && pt.y >= r.top && pt.y <= r.bottom)
        }
        EE_UNITS_GHOST_POINT_UNIT_OR_TILE => i64::from(crate::gamecpp::utilities::ee_gamecpp_point_unit_or_tile(
            a as usize as *const c_void,
            b as usize as *mut *mut c_void,
            c as usize as *mut c_void,
            true,
        )),
        EE_UNITS_GHOST_GET_MODEL => {
            let _ = ghost_model();
            0
        }
        EE_UNITS_GHOST_PICK_UNIT => {
            #[cfg(not(test))]
            {
                crate::gamecpp::picker::ee_gamecpp_picker_pick(
                    crate::gamecpp::picker::unit_picker() as *mut c_void,
                    a as usize as *const f32,
                    0,
                    true,
                ) as usize as i64
            }
            #[cfg(test)]
            0
        }
        EE_UNITS_GHOST_POINT_TILE_XY => {
            let xy = c as usize as *mut c_long;
            crate::gamecpp::utilities::ee_gamecpp_point_tile_xy(
                a as usize as *const c_void,
                b as usize as *mut *mut c_void,
                xy,
                xy.add(1),
                true,
            );
            0
        }
        EE_UNITS_GHOST_NEW => {
            #[cfg(not(test))]
            {
                let unit_type = rec::uc(a as usize).mUnitType;
                let obj = Box::into_raw(Box::new(EeGhostUnitObj {
                    fields: core::mem::zeroed(),
                    m_transformation: ee_base::math::types::GeTransformation::IDENTITY,
                }));
                ee_sim::units::ghost_more::ee_units_ghost_more(
                    ee_sim::units::ghost_more::EE_UNITS_GHOST_M_DO_CONSTRUCT,
                    obj.cast(),
                    b as usize as *mut c_void,
                    i64::from(unit_type),
                    c,
                );
                obj as usize as i64
            }
            #[cfg(test)]
            0
        }
        EE_UNITS_GHOST_M_START_FRAME => {
            let model = ghost_model();
            let frames = (*(model as *const ee_data::tables::EeDataGraphicObjectFields)).mStartFrames;
            frames[b as usize] as i64
        }
        EE_UNITS_GHOST_M_CLASS_NAME => class_name_ptr(g_fields().mUnitClass as usize) as usize as i64,
        _ => 0,
    }
}

/// Rust-allocated `EEGhostUnit` (`EeUnitsGhostFields` base + `GETransformation mTransformation`).
#[cfg(not(test))]
#[repr(C)]
pub(crate) struct EeGhostUnitObj {
    pub fields: ee_sim::records::EeUnitsGhostFields,
    pub m_transformation: ee_base::math::types::GeTransformation,
}
