//! `EESEARust.cpp` host (`ee_screenscpp_seax`) answered directly in Rust (sim round 4).
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]
#![cfg_attr(test, allow(unused_imports, dead_code, unused_variables))]

use core::cell::RefCell;
use core::ffi::{c_long, c_ulong, c_void};
use core::ptr::{addr_of, addr_of_mut, null_mut};

use ee_base::fs::cppfile::ee_fs_file_read;
use ee_base::fs::spec::EeFsSpec;
use ee_base::math::types::{Ge3DPoint, GeRectangle, GeTransformation};
use ee_sim::world::layout::layout;

use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::globals as g;
use crate::gamecpp::records::{self as rec};
use crate::gamecpp::P;
use crate::rts::mouse::EeRtsMouseFields;

/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    use core::ffi::c_void;
    extern "C" {
        pub fn ee_screenscpp_seax_cpp(
            op: u32,
            p: *mut c_void,
            q: *mut c_void,
            t: *mut f32,
            i: *mut i32,
            f: *mut f32,
        ) -> isize;
        pub fn ee_screenscpp_sea_new(kind: u32, obj: *mut c_void, args: *const i32) -> *mut c_void;
        pub fn ee_units_eu_body(op: i32, unit: *mut c_void, a: i64, b: i64, c: i64) -> i64;
        pub fn ee_units_cu_body(op: i32, unit: *mut c_void, a: i64, b: i64, c: i64) -> i64;
        pub fn ee_units_unit_call(op: i32, unit: *mut c_void, a: i64, b: i64, c: i64, d: i64) -> i64;
        pub fn ee_units_ghost_create(kind: i64, player: *mut c_void, rotation: f32, is_move: u8);
        pub fn ee_units_store_set_location(id: u32, unit: usize, x: u32, y: u32, z: u32);
        #[cfg_attr(windows, link_name = "?gUnitPicker@@3VEEUnitPicker@@A")]
        #[cfg_attr(not(windows), link_name = "gUnitPicker")]
        pub static mut gUnitPicker: u8;
    }
}

#[derive(Default)]
struct SeaxScratch {
    longs: [c_long; 4],
    walls: Vec<u64>,
    read_count: c_ulong,
    t: GeTransformation,
    rect: GeRectangle,
}

thread_local! {
    static SEAX: RefCell<SeaxScratch> = RefCell::new(SeaxScratch::default());
}

unsafe fn sep_unit(id: i32) -> usize {
    crate::rts::units::ee_rts_unit_resolve(id as u32) as usize
}

unsafe fn unit_deref(u: usize) {
    if u == 0 {
        return;
    }
    let rc = u as *mut c_long;
    *rc -= 1;
    if *rc == 0 {
        #[cfg(not(test))]
        sys::ee_units_unit_call(ee_sim::units::unit_calls::EE_UNITS_VC_LAST_DEREFERENCE, u as *mut c_void, 0, 0, 0, 0);
    }
}

/// `ee_screenscpp_seax` (was `EESEARust.cpp`).
/// cbindgen:ignore
#[export_name = "ee_screenscpp_seax"]
#[allow(unused_variables)]
pub unsafe extern "C" fn seax(op: u32, p: *mut c_void, q: *mut c_void, t: *mut f32, i: *mut i32, f: *mut f32) -> isize {
    use crate::screens::editor_actions::*;
    use crate::screens::editor_place::*;
    use crate::screens::editor_seax::*;
    use crate::screens::editor_whole::*;
    let iv = |idx: usize| *i.add(idx);
    let fv = |idx: usize| *f.add(idx);
    match op {
        x if x == EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_CONTINENTS_CLEAR => {
            let cm = addr_of!(gobj::gContinentManager) as *mut ee_sim::astar::cm::EeAStarCmRecord;
            ee_sim::astar::cm_inline::ee_astar_cm_clear_world(cm, rec::g_rts().mMap as usize as u64);
            0
        }
        x if x == EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_CONTINENTS_BUILD => {
            let cm = addr_of!(gobj::gContinentManager) as *mut ee_sim::astar::cm::EeAStarCmRecord;
            ee_sim::astar::cm_inline::ee_astar_cm_build_regions_world(cm, rec::g_rts().mMap as usize as u64);
            0
        }
        x if x == EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_INFLUENCE => {
            crate::gamecpp::h(
                crate::gamecpp::O::WCreateInfluenceTable,
                rec::g_world(),
                &[rec::g_rts().mMap as usize as i64],
            );
            0
        }
        x if x == EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_LOAD_MEDIA => {
            #[cfg(not(test))]
            {
                let pl = rec::g_player(iv(0) as usize);
                let node = crate::tech_tree::objects::ee_gamecpp_tech_obj_get(
                    addr_of!(gobj::gTechTree) as *mut c_void,
                    iv(1) as c_long,
                ) as *const ee_sim::tech::nodes::EeTechNodeFields;
                ee_sim::units::host_fwd::player_class_media(
                    pl as u64,
                    (*(*node).mData).mUnitClass,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                );
            }
            0
        }
        x if x == EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_UNLOAD_MEDIA => {
            #[cfg(not(test))]
            {
                let pl = rec::g_player(iv(0) as usize);
                let node = crate::tech_tree::objects::ee_gamecpp_tech_obj_get(
                    addr_of!(gobj::gTechTree) as *mut c_void,
                    iv(1) as c_long,
                ) as *const ee_sim::tech::nodes::EeTechNodeFields;
                ee_sim::units::host_fwd::player_class_media(
                    pl as u64,
                    (*(*node).mData).mUnitClass,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                );
            }
            0
        }
        x if x == EE_SCREENS_SEAX_SEP + EE_SCREENS_SEP_LOAD_MEDIA => {
            #[cfg(not(test))]
            {
                let pl = rec::g_player(iv(0) as usize);
                ee_sim::units::host_fwd::player_class_media(
                    pl as u64,
                    iv(1) as c_long,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                );
            }
            0
        }
        x if x == EE_SCREENS_SEAX_SEP + EE_SCREENS_SEP_LIFT => {
            #[cfg(not(test))]
            {
                let u = sep_unit(iv(0));
                sys::ee_units_eu_body(
                    ee_sim::units::eu_body::EE_UNITS_EU_DO_MOVE_TO,
                    u as *mut c_void,
                    -10000,
                    -10000,
                    1,
                );
            }
            0
        }
        x if x == EE_SCREENS_SEAX_SEP + EE_SCREENS_SEP_GHOST_FOR => {
            #[cfg(not(test))]
            {
                let u = sep_unit(iv(0));
                let cls = rec::un(u).mUnitClass as usize;
                let ut = (*rec::uc_fields(cls)).mUnitType;
                let pl = rec::rts(u).mPlayer;
                sys::ee_units_ghost_create(ut as i64, pl.cast(), fv(0), 1);
            }
            0
        }
        x if x == EE_SCREENS_SEAX_SEP + EE_SCREENS_SEP_SET_LOCATION => {
            let u = sep_unit(iv(0));
            let cx = rec::un(u).mComplexUnit as usize;
            let dst = (cx + layout().complex_location as usize) as *mut GeTransformation;
            let val = *(t as *const GeTransformation);
            *dst = val;
            #[cfg(not(test))]
            if rec::rts(cx).mInUnitStore {
                sys::ee_units_store_set_location(
                    rec::rts(cx).mUnitID,
                    cx,
                    val.m[0][3].to_bits(),
                    val.m[1][3].to_bits(),
                    val.m[2][3].to_bits(),
                );
            }
            0
        }
        x if x == EE_SCREENS_SEAX_SEP + EE_SCREENS_SEP_DELETE => {
            #[cfg(not(test))]
            {
                let args = [iv(0), 0, 0, 0];
                sys::ee_screenscpp_sea_new(EE_SCREENS_SEW_DELETE_UNIT, null_mut(), args.as_ptr());
            }
            0
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_SET_MESSAGE => {
            let a = p as *mut crate::gamecpp::game_actions_cpp_host::EeARustObj;
            (*a).fields.mMessage = q;
            0
        }
        EE_SCREENS_SEAX_NEW_SCENARIO_MANAGER => {
            let wf = rec::g_fields();
            let old = wf.mScenarioManager as P;
            wf.mScenarioManager =
                (crate::gamecpp::h(crate::gamecpp::O::StNewScenarioManager, 0, &[]) as usize as *mut c_void).cast();
            if old != 0 {
                crate::gamecpp::h(crate::gamecpp::O::StDeleteScenario, old, &[]);
            }
            0
        }
        EE_SCREENS_SEAX_NEW_ENVIRONMENT_MANAGER => {
            let wf = rec::g_fields();
            let old = wf.mEnvironmentManager as P;
            wf.mEnvironmentManager =
                (crate::gamecpp::h(crate::gamecpp::O::StNewEnvironmentManager, 0, &[]) as usize as *mut c_void).cast();
            if old != 0 {
                crate::gamecpp::h(crate::gamecpp::O::StDeleteEnvironment, old, &[]);
            }
            0
        }
        EE_SCREENS_SEAX_MAP_SET => {
            crate::gamecpp::h(crate::gamecpp::O::WSetMap, rec::g_world(), &[p as usize as i64]);
            0
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_MESSAGE_TYPE => crate::lle::nemsg::message_type(p as P) as isize,
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_MESSAGE_UNIT => {
            let at = crate::gamecpp::mrecord::ee_gamecpp_mrecord_field(p, 1, 4) as *const u32;
            at.read_unaligned() as usize as isize
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_MESSAGE_RELEASE => {
            crate::lle::nemsg::release(p as P);
            0
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_MESSAGE_UNIT_TYPE => {
            let at = crate::gamecpp::mrecord::ee_gamecpp_mrecord_field(p, 4, 4) as *const i32;
            at.read_unaligned() as isize
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_PICK_AT_MOUSE => {
            #[cfg(not(test))]
            {
                let mouse = *addr_of!(g::gMouse) as *const EeRtsMouseFields;
                let pt = [(*mouse).mPosition.x, (*mouse).mPosition.y];
                crate::gamecpp::picker::ee_gamecpp_picker_pick(
                    addr_of_mut!(sys::gUnitPicker).cast(),
                    pt.as_ptr(),
                    0,
                    false,
                ) as usize as isize
            }
            #[cfg(test)]
            0
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_UNIT_RELEASE => {
            unit_deref(p as usize);
            0
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_NEW_TOGGLE => {
            let uid = rec::rts(p as usize).mUnitID;
            crate::gamecpp::mrecord::new_record(
                ee_sim::message_ids::EEMessageID::kMessageAddUnitToSelectedGroup as u8,
                &[crate::gamecpp::mrecord::EeGamecppMrValue {
                    integer: uid as i64,
                    floats: [0.0; 3],
                    is_float: false,
                    string: core::ptr::null(),
                    list: core::ptr::null(),
                    list_count: 0,
                    list_element: 0,
                }],
            ) as isize
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_NEW_UNSELECT_ALL => {
            crate::gamecpp::mrecord::new_record(ee_sim::message_ids::EEMessageID::kMessageUnselectAllUnits as u8, &[])
                as isize
        }
        x if x == EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_MESSAGE_RECTANGLE => {
            let at = crate::gamecpp::mrecord::ee_gamecpp_mrecord_field(p, 3, core::mem::size_of::<GeRectangle>())
                as *const GeRectangle;
            let r = at.read_unaligned();
            SEAX.with(|s| {
                let mut b = s.borrow_mut();
                b.rect = r;
                (&b.rect as *const GeRectangle) as usize as isize
            })
        }
        EE_SCREENS_SEAX_LONG_SET => {
            SEAX.with(|s| s.borrow_mut().longs[iv(0) as usize] = iv(1) as c_long);
            0
        }
        EE_SCREENS_SEAX_LONG_GET => SEAX.with(|s| s.borrow().longs[iv(0) as usize] as i32 as isize),
        EE_SCREENS_SEAX_RAISE => {
            let mut l = SEAX.with(|s| s.borrow().longs);
            crate::gamecpp::map_more::ee_gamecpp_map_raise(
                rec::g_rts().mMap.cast(),
                &mut l[0],
                &mut l[1],
                &mut l[2],
                &mut l[3],
                fv(0),
                fv(1),
                fv(2),
                fv(3),
                iv(0) != 0,
            );
            SEAX.with(|s| s.borrow_mut().longs = l);
            0
        }
        EE_SCREENS_SEAX_UNIT_REFERENCE | EE_SCREENS_SEAX_COMPLEX_REFERENCE => {
            *(p as *mut c_long) += 1;
            0
        }
        EE_SCREENS_SEAX_UNIT_DEREFERENCE | EE_SCREENS_SEAX_COMPLEX_DEREFERENCE => {
            unit_deref(p as usize);
            0
        }
        EE_SCREENS_SEAX_OPTIONS_DIMENSIONS => {
            let (mut w, mut h) = (0 as c_long, 0 as c_long);
            crate::gamecpp::options::ee_gamecpp_options_map_dimensions(p, &mut w, &mut h);
            SEAX.with(|s| {
                let mut b = s.borrow_mut();
                b.longs[0] = w;
                b.longs[1] = h;
            });
            0
        }
        EE_SCREENS_SEAX_PLAYER_LOAD_BUTTONS => {
            #[cfg(not(test))]
            {
                let cls = rec::un(q as usize).mUnitClass as usize;
                let ut = (*rec::uc_fields(cls)).mUnitType;
                ee_sim::units::host_fwd::player_class_media(
                    p as usize as u64,
                    ut as c_long,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS,
                );
            }
            0
        }
        EE_SCREENS_SEAX_WALLS_CLEAR => {
            SEAX.with(|s| s.borrow_mut().walls.clear());
            0
        }
        EE_SCREENS_SEAX_PLAN_WALL => {
            #[cfg(not(test))]
            {
                let pl = rec::g_player(iv(0) as usize);
                let tech = (*ee_sim::units::player_objects::objects_of(pl as u64)).mTechnologies;
                let node = crate::tech_tree::objects::ee_gamecpp_tech_obj_get(tech.cast(), iv(1) as c_long)
                    as *const ee_sim::tech::nodes::EeTechNodeFields;
                let cls = rec::uc_at((*(*node).mData).mUnitClass as usize);
                let mut walls = SEAX.with(|s| core::mem::take(&mut s.borrow_mut().walls));
                ee_sim::units::uu_ffi::plan_wall(
                    fv(0),
                    fv(1),
                    fv(2),
                    fv(3),
                    cls as u64,
                    pl as u64,
                    false,
                    true,
                    &mut walls,
                );
                SEAX.with(|s| s.borrow_mut().walls = walls);
            }
            0
        }
        EE_SCREENS_SEAX_SPEC_READ => {
            let mut count: c_ulong = 0;
            ee_fs_file_read(p as *mut EeFsSpec, q.cast(), iv(0) as u32 as c_ulong, &mut count);
            SEAX.with(|s| s.borrow_mut().read_count = count);
            0
        }
        EE_SCREENS_SEAX_READ_COUNT => SEAX.with(|s| s.borrow().read_count as isize),
        EE_SCREENS_SEAX_GHOST_TRANSFORMATION => {
            let src = (p as usize + core::mem::size_of::<ee_sim::units::obj_fields::EeUnitsGhostFields>())
                as *const GeTransformation;
            *(t as *mut GeTransformation) = *src;
            0
        }
        EE_SCREENS_SEAX_CLOSEST_TILE => {
            let tr = *(t as *const GeTransformation);
            let pt = Ge3DPoint { x: tr.m[0][3], y: tr.m[1][3], z: tr.m[2][3] };
            let (mut x, mut y) = (0 as c_long, 0 as c_long);
            let mesh = crate::gamecpp::rast::mesh_of(rec::g_rts().mMap as P);
            ee_render::ge::tmobj::ee_ge_tm_closest_tile_point(mesh, &pt, &mut x, &mut y);
            SEAX.with(|s| {
                let mut b = s.borrow_mut();
                b.longs[0] = x;
                b.longs[1] = y;
            });
            0
        }
        EE_SCREENS_SEAX_PLAYER_UNLOAD_MEDIA => {
            #[cfg(not(test))]
            ee_sim::units::host_fwd::player_class_media(
                p as usize as u64,
                iv(0) as c_long,
                ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
            );
            0
        }
        EE_SCREENS_SEAX_UNIT_SET_POWER => {
            let u = p as usize;
            let cx = rec::un(u).mComplexUnit as usize;
            let stats_pow = rec::stats(rec::un(u).mStats as usize).mPower;
            rec::cx(cx).mPower = stats_pow;
            0
        }
        EE_SCREENS_SEAX_PLAYER_ADD_PENDING => {
            crate::gamecpp::h(crate::gamecpp::O::PlAddPendingUnits, p as usize, &[0, 1]);
            0
        }
        EE_SCREENS_SEAX_COMPLEX_LOCATION => {
            let loc = (p as usize + layout().complex_location as usize) as *const GeTransformation;
            *(t as *mut GeTransformation) = *loc;
            0
        }
        EE_SCREENS_SEAX_COMPLEX_MOVE_TO | EE_SCREENS_SEAX_UNIT_MOVE_TO => {
            #[cfg(not(test))]
            sys::ee_units_eu_body(ee_sim::units::eu_body::EE_UNITS_EU_DO_MOVE_TO, p, iv(0) as i64, iv(1) as i64, 1);
            0
        }
        EE_SCREENS_SEAX_T_FROM_LOCATION => {
            let cx = rec::un(p as usize).mComplexUnit as usize;
            let loc = *((cx + layout().complex_location as usize) as *const GeTransformation);
            SEAX.with(|s| s.borrow_mut().t = loc);
            0
        }
        EE_SCREENS_SEAX_T_YPR => {
            SEAX.with(|s| {
                let mut b = s.borrow_mut();
                ee_base::math::ffi::ee_ge_t_set_orientation(&mut b.t, 0, fv(0), 0.0, 0.0);
            });
            0
        }
        EE_SCREENS_SEAX_T_APPLY => {
            #[cfg(not(test))]
            {
                let cx = rec::un(p as usize).mComplexUnit;
                let tr = SEAX.with(|s| s.borrow().t);
                ee_sim::units::u12a_small::game::ee_units_cu_set_transformation(
                    cx.cast(),
                    (&tr as *const GeTransformation).cast(),
                    true,
                );
            }
            0
        }
        EE_SCREENS_SEAX_COMPLEX_UNLOAD => {
            #[cfg(not(test))]
            {
                let loc = *((p as usize + layout().complex_location as usize) as *const GeTransformation);
                sys::ee_units_cu_body(
                    ee_sim::units::cu_cargo::EE_UNITS_CU_DO_UNLOAD_CARGO_AT,
                    p,
                    q as usize as c_ulong as i64,
                    (&loc as *const GeTransformation) as usize as i64,
                    0,
                );
            }
            0
        }
        _ => {
            #[cfg(not(test))]
            {
                sys::ee_screenscpp_seax_cpp(op, p, q, t, i, f)
            }
            #[cfg(test)]
            0
        }
    }
}
