//! `EEARust.cpp` host (`ee_screenscpp_ga`) answered directly in Rust (sim round 4).
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use core::cell::RefCell;
use core::ffi::{c_long, c_ulong, c_void};
use core::ptr::{addr_of_mut, null_mut};

use ee_base::math::types::Ge3DPoint;
use ee_sim::world::layout::layout;

use crate::gamecpp::records::{self as rec};
use crate::gamecpp::P;

/// cbindgen:ignore
#[cfg(not(test))]
mod sys {
    use core::ffi::{c_long, c_ulong, c_void};
    use ee_base::math::types::Ge3DPoint;
    extern "C" {
        pub fn ee_screenscpp_ga_cpp(op: u32, r: *mut c_void, p: *mut c_void, i: *mut i64, f: *mut f32) -> i64;
        pub fn ee_units_eu_can_gather(
            unit: *mut c_void,
            other: *mut c_void,
            x: c_long,
            y: c_long,
            visible: bool,
            ignore_amount: bool,
        ) -> i32;
        pub fn ee_units_lf_can_heal(unit: u64, target: u64) -> u8;
        pub fn ee_combat_is_seen_by(unit: *mut c_void, player: *mut c_void, flag: bool) -> bool;
        pub fn ee_units_uck_dispatch(
            row: usize,
            cls: *mut c_void,
            unit: *mut c_void,
            a: u64,
            b: i64,
            c: i64,
            out: *mut f32,
        ) -> i64;
        pub fn ee_units_events_next(list: *mut c_void, x: *mut c_long, y: *mut c_long) -> bool;
        pub fn ee_gamecpp_map_closest_tile(map: *mut c_void, pt: *const Ge3DPoint, x: *mut c_long, y: *mut c_long);
        pub fn ee_gfx_geffect_get(index: c_ulong) -> *mut c_void;
        pub fn ee_gfx_manager_find(m: *mut c_void, handle: u32) -> *mut c_void;
        pub fn ee_units_statistics_record(stats: *mut c_void, op: i32, series: c_long, value: c_long);
        #[cfg_attr(windows, link_name = "?gUnitPicker@@3VEEUnitPicker@@A")]
        #[cfg_attr(not(windows), link_name = "gUnitPicker")]
        pub static mut gUnitPicker: u8;
    }
}

thread_local! {
    static GA_FARMERS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

const fn ga_k(op: u32, field: i64) -> u32 {
    (op << 8) | (field as u32)
}

unsafe fn as_unit(p: *mut c_void, is_complex: i64) -> usize {
    let _ = is_complex;
    p as usize
}

unsafe fn as_complex(p: *mut c_void, is_complex: i64) -> usize {
    if is_complex != 0 {
        p as usize
    } else if !p.is_null() {
        rec::un(p as usize).mComplexUnit as usize
    } else {
        0
    }
}

/// `ee_screenscpp_ga` (was `EEARust.cpp`).
/// cbindgen:ignore
#[export_name = "ee_screenscpp_ga"]
#[allow(unused_variables)]
pub unsafe extern "C" fn ga(op: u32, r: *mut c_void, p: *mut c_void, i: *mut i64, f: *mut f32) -> i64 {
    use crate::screens::game_actions::*;
    use crate::screens::game_actions_host::*;
    let iv = |idx: usize| *i.add(idx);
    let fv = |idx: usize| *f.add(idx);
    let cur_pl = || rec::g_player(rec::g_fields().mCurrentPlayer as usize);
    match op {
        EE_SCREENS_GA_OP_SEND | EE_SCREENS_GAH_N_INPUT => {
            crate::gamecpp::net::global().local_input(p, 0xff);
            0
        }
        EE_SCREENS_GA_OP_MESSAGE_RELEASE => {
            crate::lle::nemsg::release(p as P);
            0
        }
        EE_SCREENS_GA_OP_SAVED_GROUP_RESET => {
            #[cfg(not(test))]
            {
                let sg = ee_sim::units::player_objects::statistics_of(cur_pl() as u64);
                sys::ee_units_statistics_record(sg.cast(), 1, 0x15, 1);
            }
            0
        }
        EE_SCREENS_GA_OP_PICK => {
            #[cfg(not(test))]
            {
                let pt = [fv(0), fv(1)];
                crate::gamecpp::picker::ee_gamecpp_picker_pick(
                    addr_of_mut!(sys::gUnitPicker).cast(),
                    pt.as_ptr(),
                    0,
                    iv(0) != 0,
                ) as usize as i64
            }
            #[cfg(test)]
            0
        }
        EE_SCREENS_GA_OP_CAN_GATHER => {
            #[cfg(not(test))]
            {
                let other = iv(0) as usize;
                let rts = rec::rts(other);
                i64::from(
                    sys::ee_units_eu_can_gather(p, other as *mut c_void, rts.mTileX, rts.mTileY, false, false) != 0,
                )
            }
            #[cfg(test)]
            0
        }
        EE_SCREENS_GA_OP_CAN_HEAL => {
            #[cfg(not(test))]
            {
                i64::from(sys::ee_units_lf_can_heal(p as usize as u64, iv(0) as u64) != 0)
            }
            #[cfg(test)]
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_PROTECTED) => {
            let cx = rec::cx(as_complex(p, iv(1)));
            i64::from(cx.mIsDisabled && (cx.mDisabledReason == 0x1a || cx.mDisabledReason == 0x1c))
        }
        x if x == ga_k(EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_SEEN) => {
            #[cfg(not(test))]
            {
                i64::from(sys::ee_combat_is_seen_by(as_unit(p, iv(1)) as *mut c_void, cur_pl() as *mut c_void, true))
            }
            #[cfg(test)]
            0
        }
        x if x == ga_k(EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_IMPROVEMENT_LEVEL) => {
            let stats = rec::un(as_unit(p, iv(1))).mStats as usize;
            let levels = (stats + layout().upgrade_levels as usize) as *const i32;
            *levels.add(iv(2) as usize) as i64
        }
        x if x == ga_k(EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_LAND_BUILDING) => {
            #[cfg(not(test))]
            {
                let cls = rec::un(as_unit(p, iv(1))).mUnitClass;
                i64::from(
                    sys::ee_units_uck_dispatch(
                        ee_sim::units::cls_dispatch::EE_UNITS_BODY_IS_LAND_BUILDING,
                        cls.cast(),
                        null_mut(),
                        0,
                        0,
                        0,
                        null_mut(),
                    ) != 0,
                )
            }
            #[cfg(test)]
            0
        }
        EE_SCREENS_GAH_P_EVENT => {
            #[cfg(not(test))]
            {
                let ev_list = *((cur_pl() + core::mem::offset_of!(ee_sim::world::heads::PlayerHead, events))
                    as *const *mut c_void);
                let xy = i.add(1) as *mut c_long;
                i64::from(sys::ee_units_events_next(ev_list, xy, xy.add(1)))
            }
            #[cfg(test)]
            0
        }
        EE_SCREENS_GAH_PT_CALL => {
            let pt = [fv(0), fv(1)];
            let tile_out = i.add(1) as *mut *mut c_void;
            let x_out = i.add(2) as *mut c_long;
            let y_out = i.add(3) as *mut c_long;
            i64::from(crate::gamecpp::utilities::ee_gamecpp_point_tile_xy(
                pt.as_ptr().cast(),
                tile_out,
                x_out,
                y_out,
                iv(0) != 0,
            ))
        }
        x if x == ga_k(EE_SCREENS_GA_OP_TILE, EE_SCREENS_GA_T_DOPPEL_COUNT) => {
            crate::gamecpp::map::tile_doppelgangers(p as usize).len() as i64
        }
        x if x == ga_k(EE_SCREENS_GA_OP_TILE, EE_SCREENS_GA_T_DOPPEL_PLAYER) => {
            let dop = crate::gamecpp::map::tile_doppelgangers(p as usize)[iv(1) as usize];
            let unit = (*(dop as *const ee_sim::units::obj_fields::EeUnitsDopFields)).mUnit as usize;
            rec::rts(unit).mPlayer as usize as i64
        }
        x if x == ga_k(EE_SCREENS_GA_OP_TILE, EE_SCREENS_GA_T_DOPPEL_UNIT) => {
            let dop = crate::gamecpp::map::tile_doppelgangers(p as usize)[iv(1) as usize];
            (*(dop as *const ee_sim::units::obj_fields::EeUnitsDopFields)).mUnit as usize as i64
        }
        EE_SCREENS_GAH_FD_CLEAR => {
            GA_FARMERS.with(|v| v.borrow_mut().clear());
            0
        }
        EE_SCREENS_GAH_FD_FILL => {
            #[cfg(not(test))]
            {
                let (_, v) = ee_sim::units::uu_ffi::farm_drop_sites(p as usize as u64);
                GA_FARMERS.with(|s| s.borrow_mut().extend(v));
            }
            0
        }
        EE_SCREENS_GAH_FD_SIZE => GA_FARMERS.with(|v| v.borrow().len() as i64),
        EE_SCREENS_GAH_FD_FIRST_ID => GA_FARMERS.with(|v| rec::rts(v.borrow()[0] as usize).mUnitID as i64),
        EE_SCREENS_GAH_M_CLOSEST => {
            #[cfg(not(test))]
            {
                let pt = Ge3DPoint { x: fv(0), y: fv(1), z: fv(2) };
                sys::ee_gamecpp_map_closest_tile(
                    rec::g_rts().mMap.cast(),
                    &pt,
                    i.add(1) as *mut c_long,
                    i.add(2) as *mut c_long,
                );
            }
            0
        }
        EE_SCREENS_GAH_FX_CREATE => {
            #[cfg(not(test))]
            {
                let pt = Ge3DPoint { x: fv(0), y: fv(1), z: fv(2) };
                let geff = sys::ee_gfx_geffect_get(iv(0) as c_ulong);
                crate::gamecpp::fx_world::ee_gamecpp_fw_unit_to_point(
                    crate::gamecpp::fx_world::current(),
                    p,
                    &pt,
                    geff,
                    i.add(1) as *mut u32,
                    0,
                );
            }
            0
        }
        EE_SCREENS_GAH_FX_LOCAL => {
            #[cfg(not(test))]
            {
                let handle = *(i.add(2) as *const u32);
                let eff = sys::ee_gfx_manager_find(crate::gamecpp::fx_world::current().cast(), handle);
                let rec_ptr = *(eff as *const *mut c_void);
                crate::gamecpp::fx_world::ee_gamecpp_fw_set_local(rec_ptr.cast(), iv(1) as c_long);
            }
            0
        }
        _ => {
            #[cfg(not(test))]
            {
                sys::ee_screenscpp_ga_cpp(op, r, p, i, f)
            }
            #[cfg(test)]
            0
        }
    }
}
