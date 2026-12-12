//! `extern "C"` for the HUD controls on their records (`hud_ctl.rs`): each C++ member forwards here with its record
//! (the class's protected base) and the control (the host's object, `ee_screenscpp_hud_ctl`).
#![allow(clippy::missing_safety_doc)]

use core::ffi::c_void;

use crate::screens::command_units::{self, EeScreensCommandUnitsFields, *};
use crate::screens::hud_ctl::{Cpp, Rec};
use crate::screens::select_units::{self, EeScreensSelectUnitsFields, *};

/// A HUD control's host whose class reads are the world views' (`hud_views.rs`) and whose box lines are drawn here
/// (`hud_draw.rs`); the rest go on to [`Cpp`].
struct Views(*mut c_void, fn(u32, i64) -> Option<i64>);

impl crate::screens::hud_ctl::HudHost for Views {
    fn op(&mut self, op: u32, a: i64, b: i64, f: &mut [f32]) -> i64 {
        if op == EE_SCREENS_SU_DRAW_LINES && f.len() >= 32 && ee_render::ge::list2d::ready() {
            return crate::screens::hud_draw::select_box(f);
        }
        if let Some(r) = (self.1)(op, a) {
            return r;
        }
        crate::screens::hud_ctl::HudHost::op(&mut Cpp(self.0), op, a, b, f)
    }
}

/// The command control's host: its own ops in Rust (`command_units_ops.rs`), then [`Views`]'.
struct CuViews(*mut c_void);

impl crate::screens::hud_ctl::HudHost for CuViews {
    fn op(&mut self, op: u32, a: i64, b: i64, f: &mut [f32]) -> i64 {
        let ffi = &mut crate::screens::game_cpp::Ffi;
        if let Some(r) = crate::screens::command_units_ops::op(ffi, self.0 as usize, op, a, b, f) {
            return r;
        }
        crate::screens::hud_ctl::HudHost::op(&mut Views(self.0, crate::screens::hud_views::command_units), op, a, b, f)
    }
}

/// The select control's host: its own ops in Rust (`select_units_ops.rs`), then [`Views`]'.
struct SuViews(*mut c_void);

impl crate::screens::hud_ctl::HudHost for SuViews {
    fn op(&mut self, op: u32, a: i64, b: i64, f: &mut [f32]) -> i64 {
        let ffi = &mut crate::screens::game_cpp::Ffi;
        if let Some(r) = crate::screens::select_units_ops::op(ffi, self.0 as usize, op, a, b, f) {
            return r;
        }
        crate::screens::hud_ctl::HudHost::op(&mut Views(self.0, crate::screens::hud_views::select_units), op, a, b, f)
    }
}

/// `EEUICSelectUnits`' members: `EE_SCREENS_SU_DO_*` with the mouse location (x, y) where one is taken.
pub unsafe fn ee_screens_select_units(
    rec: *mut EeScreensSelectUnitsFields,
    ctl: *mut c_void,
    which: u32,
    x: f32,
    y: f32,
) -> i64 {
    let (r, h) = (&Rec::new(rec), &mut SuViews(ctl));
    match which {
        EE_SCREENS_SU_DO_COPY_DATA => select_units::copy_data(r, h),
        EE_SCREENS_SU_DO_DRAW => select_units::draw(r, h),
        EE_SCREENS_SU_DO_DOUBLE_CLICK => select_units::double_click(r, h),
        EE_SCREENS_SU_DO_MOUSE_L_UP => select_units::mouse_l_up(r, h),
        EE_SCREENS_SU_DO_MOUSE_MOVE => select_units::mouse_move(r, h, x, y),
        EE_SCREENS_SU_DO_START => {
            select_units::start(r, h, x, y);
            0
        }
        EE_SCREENS_SU_DO_R_DOWN => select_units::r_down(r, h),
        EE_SCREENS_SU_DO_R_UP => select_units::r_up(r, h),
        _ => 0,
    }
}

/// `EEUICCommandUnits`' members: `EE_SCREENS_CU_DO_*` with the mouse location (x, y) where one is taken.
pub unsafe fn ee_screens_command_units(
    rec: *mut EeScreensCommandUnitsFields,
    ctl: *mut c_void,
    which: u32,
    x: f32,
    y: f32,
) -> i64 {
    let (r, h) = (&Rec::new(rec), &mut CuViews(ctl));
    match which {
        EE_SCREENS_CU_DO_INIT => {
            command_units::init(r);
            0
        }
        EE_SCREENS_CU_DO_COPY_DATA => command_units::copy_data(r, h),
        EE_SCREENS_CU_DO_DRAW => command_units::draw(r, h),
        EE_SCREENS_CU_DO_MOUSE_MOVE => command_units::mouse_move(r, h, x, y),
        EE_SCREENS_CU_DO_MOUSE_R_UP => command_units::mouse_r_up(r, h),
        EE_SCREENS_CU_DO_START => {
            command_units::start(r, h, x, y);
            0
        }
        _ => 0,
    }
}

/// `EEUICSelectUnits`' constructor body (0x25958f): hidden, its click and lasso handlers referenced, always dirty.
///
/// # Safety
/// `box_` is the box being constructed (its handlers set).
pub unsafe fn ee_screens_su_construct(box_: *mut c_void) {
    ee_ui::direct::with_fields(box_, |r| r.mDisplayMode = 0);
    su_handlers(box_, crate::screens::obj_direct::ref_reference);
    crate::screens::uit_sound::su_always_dirty(box_ as usize);
}

/// `EEUICSelectUnits`' destructor body: its click and lasso handlers released.
///
/// # Safety
/// `box_` is the box being destroyed.
pub unsafe fn ee_screens_su_destroy(box_: *mut c_void) {
    su_handlers(box_, crate::screens::obj_direct::ref_release);
}

/// The box's click and lasso handlers (counted actions), each handed to `f`.
fn su_handlers(box_: *mut c_void, f: fn(usize)) {
    use crate::screens::hud_fields::EeScreensSelectUnitsObjects as SuO;
    let (click, lasso) =
        crate::screens::uit_direct::with_rec!(box_ as usize, SelectUnits, SuO, |r| (r.mClick, r.mLasso));
    f(click as usize);
    f(lasso as usize);
}

/// `EEUIRustControl`'s overrides (LLE/UI round 8: the subclasses' virtuals, by the control's kind): the toolkit
/// virtual `which` (`EE_SCREENS_RCV_*`, one the kind's mask has) on the control `ctl` with its record `rec` (the
/// kind's `EeScreens*Fields`), the help string `a` (a `UWideString*`) or the location (x, y) where one is taken; its
/// result.
///
/// # Safety
/// `ctl` is the live control of kind `kind`; `rec` its record.
pub(crate) unsafe fn ee_screens_rc_virtual(
    ctl: *mut c_void,
    rec: *mut c_void,
    kind: u32,
    which: u32,
    a: *mut c_void,
    x: f32,
    y: f32,
) -> i64 {
    use crate::screens::hud_ctl::*;
    use crate::screens::mini_map_calls::ffi as mm;
    use crate::screens::mini_map_ffi as mmf;
    use crate::screens::portrait_ffi as pt;
    // SAFETY: the contract (each arm the kind's member on its record and control)
    unsafe {
        match (kind, which) {
            (EE_SCREENS_RC_PORTRAIT, EE_SCREENS_RCV_DRAW_TEXT) => pt::ee_screens_portrait_draw_text(ctl),
            (EE_SCREENS_RC_PORTRAIT, EE_SCREENS_RCV_HELP_STRING) => pt::ee_screens_portrait_help(ctl, a) as i64,
            (EE_SCREENS_RC_PORTRAIT, EE_SCREENS_RCV_MOUSE_L_DOWN | EE_SCREENS_RCV_MOUSE_R_DOWN) => {
                pt::ee_screens_portrait_mouse_down(ctl)
            }
            (EE_SCREENS_RC_PORTRAIT, EE_SCREENS_RCV_MOUSE_MOVE) => pt::ee_screens_portrait_mouse_move(ctl),
            (EE_SCREENS_RC_SELECT_UNITS | EE_SCREENS_RC_TRIGGER_SELECT_UNITS, _) => {
                let member = match which {
                    EE_SCREENS_RCV_COPY_DATA => EE_SCREENS_SU_DO_COPY_DATA,
                    EE_SCREENS_RCV_DRAW_POLYGONS => EE_SCREENS_SU_DO_DRAW,
                    EE_SCREENS_RCV_MOUSE_L_UP => EE_SCREENS_SU_DO_MOUSE_L_UP,
                    EE_SCREENS_RCV_MOUSE_L_DOUBLE => EE_SCREENS_SU_DO_DOUBLE_CLICK,
                    EE_SCREENS_RCV_MOUSE_MOVE => EE_SCREENS_SU_DO_MOUSE_MOVE,
                    EE_SCREENS_RCV_MOUSE_R_DOWN => EE_SCREENS_SU_DO_R_DOWN,
                    EE_SCREENS_RCV_MOUSE_R_UP => EE_SCREENS_SU_DO_R_UP,
                    _ => return 0,
                };
                ee_screens_select_units(rec.cast(), ctl, member, x, y)
            }
            (EE_SCREENS_RC_COMMAND_UNITS, _) => {
                let member = match which {
                    EE_SCREENS_RCV_COPY_DATA => EE_SCREENS_CU_DO_COPY_DATA,
                    EE_SCREENS_RCV_DRAW_POLYGONS => EE_SCREENS_CU_DO_DRAW,
                    EE_SCREENS_RCV_MOUSE_MOVE => EE_SCREENS_CU_DO_MOUSE_MOVE,
                    EE_SCREENS_RCV_MOUSE_R_UP => EE_SCREENS_CU_DO_MOUSE_R_UP,
                    _ => return 0,
                };
                ee_screens_command_units(rec.cast(), ctl, member, x, y)
            }
            (EE_SCREENS_RC_MINI_MAP, EE_SCREENS_RCV_COPY_DATA) => mm::ee_screens_mm_copy_data(ctl as usize),
            (EE_SCREENS_RC_MINI_MAP, EE_SCREENS_RCV_DRAW_POLYGONS) => mm::ee_screens_mm_draw_polygons(ctl as usize),
            (EE_SCREENS_RC_MINI_MAP, EE_SCREENS_RCV_SET_LOCATION) => {
                mm::ee_screens_mm_set_location(ctl as usize, x, y);
                0
            }
            (EE_SCREENS_RC_MINI_MAP, EE_SCREENS_RCV_MOUSE_L_DOWN) => mmf::ee_screens_mini_map_left_down(ctl) as i64,
            (EE_SCREENS_RC_MINI_MAP, EE_SCREENS_RCV_MOUSE_L_UP) => mmf::ee_screens_mini_map_mouse_l_up(ctl),
            (EE_SCREENS_RC_MINI_MAP, EE_SCREENS_RCV_MOUSE_MOVE) => mmf::ee_screens_mini_map_mouse_move(ctl),
            (EE_SCREENS_RC_MINI_MAP, EE_SCREENS_RCV_MOUSE_R_DOWN) => mm::ee_screens_mm_mouse_r_down(ctl as usize),
            (EE_SCREENS_RC_MINI_MAP, EE_SCREENS_RCV_MOUSE_R_UP) => mmf::ee_screens_mini_map_right_up(ctl) as i64,
            // GetTabable (false), the command control's double click and anything else: 0
            _ => 0,
        }
    }
}
