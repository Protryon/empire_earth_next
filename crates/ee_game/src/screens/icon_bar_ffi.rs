//! Host adapter for the selected-units icon bar (`icon_bar.rs`): `shells_icon_bar.rs` owns the
//! [`IconBar`] state directly and calls these typed entry points with the control pointer; the host
//! is `EEUIRustControl`'s (`ee_screenscpp_hud_ctl`, the class's own ops through its `RustOp`).

use core::ffi::c_void;

use crate::screens::icon_bar::{IconBar, IconBarHost};

pub(crate) enum Bar {
    Control(*mut c_void),
    HudInput,
}

impl IconBarHost for Bar {
    fn op(&mut self, op: u32, a: i64, b: i64, f: &mut [f32]) -> i64 {
        let ctl = match *self {
            Self::Control(ctl) => Some(ctl),
            // The HUD publishes the marks from its model.
            Self::HudInput if op == super::icon_bar::EE_SCREENS_IB_OP_DIRTY => return 0,
            Self::HudInput => None,
        };
        let (op, a) = crate::screens::icon_bar::hud_op(op, a);
        let class = crate::screens::hud_ctl::EE_SCREENS_HC_CLASS;
        if op >= class {
            if let Some(r) = crate::screens::hud_views::icon_bar(op - class, a, b) {
                return r;
            }
        }
        if ctl.is_some() && op >= class && ee_render::ge::list2d::ready() {
            if let Some(r) = crate::screens::hud_draw::icon_bar(op - class, a, f) {
                return r;
            }
        }
        if op >= class {
            if let Some(m) = crate::screens::hud_sends::icon_bar(op - class, a, b) {
                crate::screens::hud_sends::send(&m);
                return 0;
            }
        }
        if op >= class {
            let ffi = &mut crate::screens::game_cpp::Ffi;
            if let Some(r) = crate::screens::icon_bar_ops::op(ffi, ctl.map(|p| p as usize), op - class, a, b, f) {
                return r;
            }
        }
        crate::screens::hud_ctl::HudHost::op(
            &mut crate::screens::hud_ctl::Cpp(ctl.expect("toolkit-only icon bar operation")),
            op,
            a,
            b,
            f,
        )
    }
}

/// Creates the state of a bar `width` x `height` and returns `(state, icon_rect)`.
pub(crate) fn new(width: f32, height: f32) -> (IconBar, [f32; 4]) {
    let state = IconBar::new(width, height);
    let r = state.icon;
    (state, [r.left, r.top, r.right, r.bottom])
}

/// The destructor: the snapshot's buttons released, the state dropped.
pub(crate) fn free(mut state: IconBar, bar: *mut c_void) {
    state.release(&mut Bar::Control(bar));
}

/// `CopyData`.
pub(crate) fn copy_data(state: &mut IconBar, bar: *mut c_void) -> i64 {
    state.copy_data(&mut Bar::Control(bar))
}

/// `DrawPolygons`.
pub(crate) fn draw(state: &mut IconBar, bar: *mut c_void) -> i64 {
    state.draw(&mut Bar::Control(bar))
}

/// `MouseLButtonUp`.
pub(crate) fn mouse_l_up(state: &mut IconBar, bar: *mut c_void) -> i64 {
    state.mouse_l_up(&mut Bar::Control(bar))
}

/// `MouseRButtonUp`.
pub(crate) fn mouse_r_up(state: &mut IconBar, bar: *mut c_void) -> i64 {
    state.mouse_r_up(&mut Bar::Control(bar))
}

/// `MouseMove`.
pub(crate) fn mouse_move(state: &mut IconBar, bar: *mut c_void) -> i64 {
    state.mouse_move(&mut Bar::Control(bar))
}

/// `Update`.
pub(crate) fn update(state: &mut IconBar, bar: *mut c_void) {
    state.update(&mut Bar::Control(bar));
}
