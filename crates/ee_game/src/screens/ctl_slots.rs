//! The game's control kinds' overrides of `UIControl`'s once-virtual members (LLE/UI round 11; ee_ui ctlslots.rs):
//! exactly the kind's own (ee_ui asks its base kinds after it, down to the toolkit's bodies). Registered at start
//! (`ee_rust_init`).
use core::ffi::c_void;

use ee_ui::controlobj::{EeUiControlFields, EeUiControlKind as K, EeUiControlSlot as S};

use crate::screens::hud_direct::CppWide;
use crate::screens::hud_fields::EeScreensUpgradeCallObjects;

/// The kind's override of the slot (`None`: the kind's base's body runs).
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub(crate) fn slot(k: K, r: *mut EeUiControlFields, s: S, a: isize, _b: isize, f: *mut f32) -> Option<isize> {
    // SAFETY: ee_ui's contract: the live control's record, four floats
    let (ctl, x, y) = unsafe { ((*r).mCpp, *f, *f.add(1)) };
    match k {
        K::RustControl => rust_control(s),
        K::Upgrade | K::Attribute => upgrade(k, ctl, s, a, x, y),
        _ => None,
    }
}

/// The base game control consumes these input slots.
fn rust_control(s: S) -> Option<isize> {
    match s {
        S::MouseLButtonDown
        | S::MouseLButtonUp
        | S::MouseMove
        | S::MouseRButtonDown
        | S::MouseRButtonUp
        | S::TabbedTo
        | S::TabbedFrom
        | S::UpdateKeyboard => Some(0),
        _ => None,
    }
}

/// The improvement button's call record (`EEUIBUpgradeCall`): the pointers, the held text, the reason.
#[repr(C)]
struct UpgradeCall {
    o: EeScreensUpgradeCallObjects,
    text: CppWide,
    reason: CppWide,
}

/// `f(the call record of the button with the out text out (the reason's for `reason`) and the location)`.
fn with_upgrade_call<R>(
    button: *mut c_void,
    out: *mut c_void,
    reason: bool,
    location: Option<[f32; 2]>,
    f: impl FnOnce(*mut c_void) -> R,
) -> R {
    use ee_base::ustring::ee_uwstring_new;
    let loc = location.unwrap_or_default();
    let o = EeScreensUpgradeCallObjects {
        mButton: button,
        mOut: out,
        mLocation: if location.is_some() { loc.as_ptr().cast::<c_void>() } else { core::ptr::null() },
    };
    let mut call =
        UpgradeCall { o, text: CppWide { rec: ee_uwstring_new() }, reason: CppWide { rec: ee_uwstring_new() } };
    if reason {
        call.o.mOut = core::ptr::from_mut(&mut call.reason).cast();
    }
    let r = f(core::ptr::from_mut(&mut call).cast());
    // SAFETY: the two strings were made here and nothing holds them
    unsafe {
        call.text.free();
        call.reason.free();
    }
    r
}

/// Attribute buttons inherit just the improvement button's copy operation.
fn upgrade(k: K, ctl: *mut c_void, s: S, a: isize, x: f32, y: f32) -> Option<isize> {
    if k == K::Attribute {
        match s {
            S::CopyData => (),
            S::TabbedTo | S::TabbedFrom | S::UpdateKeyboard => return Some(0),
            _ => return None,
        }
    }
    use crate::screens::hud_bodies_ffi as upb;
    use crate::screens::upgrade_ffi as up;
    let btn = ctl as usize;
    let call = |out: *mut c_void, reason: bool, loc: Option<[f32; 2]>, f: fn(*mut c_void) -> i64| {
        with_upgrade_call(ctl, out, reason, loc, f) as i32 as isize
    };
    Some(match s {
        S::CopyData => upb::ee_screens_upb_copy_data(btn) as i32 as isize,
        S::GetHelpString => call(a as *mut c_void, false, None, |c| up::ee_screens_upgrade_help(c) as i64),
        S::ButtonDown => {
            upb::ee_screens_upb_button_down(btn);
            0
        }
        S::ButtonUp => call(core::ptr::null_mut(), true, None, |c| {
            up::ee_screens_upgrade_button_up(c);
            0
        }),
        S::MouseMove => call(core::ptr::null_mut(), false, Some([x, y]), up::ee_screens_upgrade_mouse_move),
        S::MouseOver => {
            upb::ee_screens_upb_mouse_over(btn);
            0
        }
        S::MouseRButtonDown => upb::ee_screens_upb_right_down(btn) as i32 as isize,
        S::MouseRButtonUp => call(core::ptr::null_mut(), false, None, up::ee_screens_upgrade_mouse_r_up),
        _ => return None,
    })
}

// ---- the C++ shims of qualified and virtual calls on the game's controls, answered here (LLE/UI round 11)

/// The improvement button's call record `call`'s button and its held text.
fn up_call(call: usize) -> (*mut c_void, *mut c_void) {
    let c = call as *mut UpgradeCall;
    // SAFETY: the shim's contract: a live EEUIBUpgradeCall (this file's UpgradeCall's layout)
    unsafe { ((*c).o.mButton, core::ptr::addr_of_mut!((*c).text) as *mut c_void) }
}
/// `UPX_BUTTON->UIControl::GetHelpString(a == 0 ? *mOut : mText)`.
pub(crate) fn upx_base_help(call: usize, a: i64, _b: i64) {
    let (btn, text) = up_call(call);
    // SAFETY: the live call record
    let out = if a == 0 { unsafe { (*(call as *const UpgradeCall)).o.mOut } } else { text };
    ee_ui::ctlslots::base_of(btn, K::Plain, S::GetHelpString, out as isize, 0, &ee_ui::ctlslots::NO_F);
}
/// `UPX_BUTTON->UIButton::ButtonUp()`.
pub(crate) fn upx_base_button_up(call: usize, _a: i64, _b: i64) {
    ee_ui::ctlslots::base_of(up_call(call).0, K::Button, S::ButtonUp, 0, 0, &ee_ui::ctlslots::NO_F);
}
/// `UPX_BUTTON->UIButton::MouseMove(*mLocation)`.
pub(crate) fn upx_base_move(call: usize, _a: i64, _b: i64) -> i64 {
    // SAFETY: the live call record; its location a GE2DPoint (two floats)
    let p = unsafe { (*(call as *const UpgradeCall)).o.mLocation } as *const f32;
    // SAFETY: as above
    let f = unsafe { [*p, *p.add(1), 0.0, 0.0] };
    ee_ui::ctlslots::base_of(up_call(call).0, K::Button, S::MouseMove, 0, 0, &f) as i32 as i64
}
/// `UPX_BUTTON->GetHelpString(mText)`.
pub(crate) fn upx_help_text(call: usize, _a: i64, _b: i64) {
    let (btn, text) = up_call(call);
    ee_ui::ctlslots::slot_of(btn, S::GetHelpString, text as isize, 0, &ee_ui::ctlslots::NO_F);
}
