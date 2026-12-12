//! `UIControl.cpp`'s C++ logic in Rust over one-statement shims (UI lane round 10): the control's host's event
//! case ([`control_call`], plugged in as `ee_ui_control_host` before `UIControl::HostOp`), the shared UI keys the
//! first control looks up, the mouse dispatch's button and handler calls (`mouse_ffi.rs`) and the manager bitmap a
//! whole object asks for. The control's record and methods were already Rust (`controlobj.rs`, `mouse.rs`).

// the logic is the game's hosts (absent from the crate's own tests)
#![cfg_attr(test, allow(dead_code))]

use crate::lle_cpp::{Cpp, HostArgs};
use crate::mouse::{ButtonQuery, ControlMouseCall};
use crate::obj::EeUiOp as Op;
use core::ffi::c_void;
use ee_base::input::bindings::CONTROL_KEYS;

/// The control's host's moved cases (`UIControl::HostOp`); `None` for the C++ host's.
pub(crate) fn control_call<C: Cpp + ?Sized>(c: &mut C, h: &HostArgs) -> Option<isize> {
    match h.op {
        Op::FormEventCall => {
            event_call4(c, h.pa(), h.b);
            Some(0)
        }
        _ => None,
    }
}

/// Event `event`'s `b`: 0 `Uninitialize()`, 1 `Dereference()`, 2 `Reference()`, 3 `Initialize()`.
pub(crate) fn event_call4<C: Cpp + ?Sized>(c: &mut C, event: usize, b: isize) {
    match b {
        0 => c.event_uninitialize(event),
        1 => c.event_dereference(event),
        2 => c.event_reference(event),
        _ => c.event_initialize(event),
    }
}

/// The control's host: [`control_call`], then `UIControl::HostOp`.
///
/// # Safety
/// The C++ class's host contract: `obj` its live object, `f` the live floats its op reads and writes.
#[cfg(not(test))]
pub(crate) unsafe fn ee_ui_control_host(
    obj: *mut core::ffi::c_void,
    op: crate::obj::EeUiOp,
    a: isize,
    b: isize,
    c: isize,
    d: isize,
    f: *mut f32,
) -> isize {
    // SAFETY: the host contract, the arguments as given
    unsafe { crate::lle_cpp::host(control_call, &[crate::lle_hosts::control], obj, op, a, b, c, d, f) }
}

/// The first control's key lookup (`UIControl::UIControl`): every shared key, unless the space key is set.
pub(crate) fn fetch_keys<C: Cpp + ?Sized>(c: &mut C) {
    if c.control_keys_ready() {
        return;
    }
    for (slot, &code) in CONTROL_KEYS.iter().enumerate() {
        c.control_key_fetch(slot as u32, code);
    }
}

/// The mouse dispatch's question to a button (`ee_uicpp_control_mouse` 0..7 of old).
pub(crate) fn button<C: Cpp + ?Sized>(c: &mut C, right: bool, q: ButtonQuery) -> bool {
    let entity = if right { c.mouse_r_button() } else { c.mouse_l_button() };
    match q {
        ButtonQuery::JustDoublePressed => c.entity_just_double_pressed(entity),
        ButtonQuery::JustUnpressed => c.entity_just_unpressed(entity),
        ButtonQuery::Value => c.entity_value(entity) != 0,
        ButtonQuery::JustPressed => c.entity_just_pressed(entity),
    }
}

/// The mouse dispatch's handler call on the control (`location` the `GE2DPoint*` handed back to `MouseMove`).
pub(crate) fn handler<C: Cpp + ?Sized>(c: &mut C, control: usize, location: usize, call: ControlMouseCall) -> i32 {
    match call {
        ControlMouseCall::LeftDouble => c.control_mouse_left_double(control),
        ControlMouseCall::LeftUp => c.control_mouse_left_up(control),
        ControlMouseCall::LeftDown => c.control_mouse_left_down(control),
        ControlMouseCall::RightUp => c.control_mouse_right_up(control),
        ControlMouseCall::RightDown => c.control_mouse_right_down(control),
        ControlMouseCall::Move => c.control_mouse_move(control, location),
    }
}

/// The manager's bitmap index (`EeUiManagerCall::Bitmap`) of a whole object's `EeUiOp::ManagerBitmap` `a`: the scroll
/// bar's eight, the check box's six, the radio button's four.
const OBJ_MANAGER_BITMAPS: [u32; 18] = [2, 8, 3, 9, 6, 4, 7, 5, 11, 13, 12, 14, 15, 16, 17, 19, 18, 20];

/// `EeUiOp::ManagerBitmap`'s `a` as the manager's bitmap index.
pub(crate) fn ee_ui_obj_manager_bitmap(a: isize) -> u32 {
    OBJ_MANAGER_BITMAPS[a as usize]
}

/// The constructor's key lookup.
#[cfg(not(test))]
pub(crate) fn ee_ui_control_fetch_keys() {
    fetch_keys(&mut crate::lle_cpp::Ffi);
}

/// The border colours every control's border draws with (`UIControl::SetBorderColors`; once the statics
/// `sDarkBorder`, black, and `sLightBorder`, white): dark then light, red, green, blue.
static BORDER_COLORS: std::sync::Mutex<[[f32; 3]; 2]> = std::sync::Mutex::new([[0.0; 3], [1.0; 3]]);

/// `UIControl::SetBorderColors(dark, light)`.
///
/// # Safety
/// `dark` and `light` three live floats each.
pub unsafe fn ee_ui_set_border_colors(dark: *const f32, light: *const f32) {
    // SAFETY: the contract
    let (d, l) = unsafe { ([*dark, *dark.add(1), *dark.add(2)], [*light, *light.add(1), *light.add(2)]) };
    *BORDER_COLORS.lock().unwrap_or_else(|e| e.into_inner()) = [d, l];
}

/// `UIControl::DrawBorder`: [`crate::draw2d::ee_ui_draw_border`] in the border colours.
///
/// # Safety
/// As `ee_ui_draw_border`.
pub(crate) unsafe fn ee_ui_control_draw_border(
    rasterizer: *mut c_void,
    screen: u32,
    rect: crate::rect::UiRect,
    thickness: u32,
    opacity: f32,
    border_type: u32,
) -> i32 {
    let [dark, light] = *BORDER_COLORS.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: the contract; the colours are three floats each
    unsafe {
        crate::draw2d::ee_ui_draw_border(
            rasterizer,
            screen,
            rect,
            thickness,
            opacity,
            border_type,
            light.as_ptr(),
            dark.as_ptr(),
        )
    }
}

/// UIControl's constructor: its two background rhombi made (UIControl.cpp's shims), the record's state
/// ([`crate::controlobj::ee_ui_control_init`] over [`ee_ui_control_host`]) with the border type, the shared keys looked up.
///
/// # Safety
/// `rec` is the live base of the C++ control `cpp`; `rect` four live floats.
#[cfg(not(test))]
#[allow(clippy::too_many_arguments)]
pub unsafe fn ee_ui_control_construct(
    rec: &mut crate::controlobj::EeUiControlFields,
    cpp: *mut c_void,
    control_type: u32,
    id: u32,
    rect: *const f32,
    form: *mut c_void,
    index: u32,
    border_thickness: u32,
    border_type: u32,
) {
    // SAFETY: the contract; the rhombi are the record's before its state (the C++ constructor's order)
    unsafe {
        rec.mBgRhombus = crate::lle_hosts::ge::rhombus_new() as *mut c_void;
        rec.mCopiedBgRhombus = crate::lle_hosts::ge::rhombus_new() as *mut c_void;
        crate::controlobj::ee_ui_control_init(
            rec,
            cpp,
            Some(ee_ui_control_host),
            control_type,
            id,
            rect,
            form,
            index,
            border_thickness,
        );
        rec.mBorderType = border_type;
    }
    ee_ui_control_fetch_keys();
}

/// UIControl's destructor: each class's part by the control's kind (the most derived first: ctlslots.rs), then every
/// trigger event released and the two rhombi deleted.
///
/// # Safety
/// `rec` a live record [`ee_ui_control_construct`] set up, its control being destroyed.
#[cfg(not(test))]
pub(crate) fn ee_ui_control_destruct(rec: &mut crate::controlobj::EeUiControlFields) {
    // SAFETY: the contract
    unsafe {
        crate::ctlslots::drop_kinds(rec);
        crate::controlobj::ee_ui_control_release(rec);
        crate::lle_hosts::ge::prim_delete(rec.mBgRhombus as usize);
        crate::lle_hosts::ge::prim_delete(rec.mCopiedBgRhombus as usize);
    }
}

/// C++ `UIControl` head layout: `UIEntity` (`unsigned long mType`) followed by `EeUiControlFields`.
#[repr(C)]
pub struct RustControlHead {
    pub entity_type: u32,
    pub fields: crate::controlobj::EeUiControlFields,
}

/// Generic `Box::from_raw` deallocator stored in `EeUiControlFields::mRustFree` for Rust-allocated controls.
///
/// # Safety
/// `p` must have been allocated with `Box::into_raw(Box::new(val: T))` and not yet freed.
pub unsafe fn free_box<T>(p: *mut c_void) {
    // SAFETY: the contract
    drop(unsafe { Box::from_raw(p as *mut T) });
}

/// Destroys and frees a Rust-allocated `UIControl` directly from Rust (`form_delete_part` / `obj_delete_part`).
/// Returns `true` if destroyed & freed (or NULL), `false` if C++-allocated (caller uses C++ `delete`).
///
/// # Safety
/// `obj` is NULL or a live `UIControl*` not used again.
#[cfg(not(test))]
pub(crate) unsafe fn delete_control_rust(obj: *mut c_void) -> bool {
    if obj.is_null() {
        return true;
    }
    let head = obj as *mut RustControlHead;
    // SAFETY: `obj` is a live `UIControl*`
    let free_fn = unsafe { (*head).fields.mRustFree };
    if let Some(f) = free_fn {
        // SAFETY: `head` is live; destruct runs before freeing its allocation
        unsafe {
            ee_ui_control_destruct(&mut *core::ptr::addr_of_mut!((*head).fields));
            f(obj);
        }
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lle_cpp::Fake;

    #[test]
    fn event_case_picks_by_b_and_other_ops_are_the_cpp_hosts() {
        let mut fake = Fake::default();
        let mut f = [0.0f32; 4];
        for b in 0..4 {
            assert_eq!(control_call(&mut fake, &HostArgs::new(1, Op::FormEventCall, [6, b, 0, 0], &mut f)), Some(0));
        }
        assert_eq!(control_call(&mut fake, &HostArgs::new(1, Op::CtlHide, [0; 4], &mut f)), None);
        assert_eq!(
            fake.calls(),
            "event_uninitialize(6)\nevent_dereference(6)\nevent_reference(6)\nevent_initialize(6)"
        );
    }

    #[test]
    fn keys_are_fetched_once_in_the_constructors_order() {
        let mut fake = Fake::default();
        fetch_keys(&mut fake);
        let calls = fake.calls();
        assert!(calls.starts_with("control_keys_ready()\ncontrol_key_fetch(0, 57)\ncontrol_key_fetch(1, 28)\n"));
        assert!(calls.ends_with("control_key_fetch(23, 210)"));
        assert_eq!(fake.log.len(), 25);
        let mut fake = Fake::default();
        fake.answer("control_keys_ready", &[1]);
        fetch_keys(&mut fake);
        assert_eq!(fake.log.len(), 1);
    }

    #[test]
    fn buttons_and_handlers() {
        let mut fake = Fake::default();
        fake.answer("mouse_l_button", &[3, 3]).answer("mouse_r_button", &[4, 4]).answer("entity_value", &[1]);
        assert!(!button(&mut fake, false, ButtonQuery::JustDoublePressed));
        assert!(button(&mut fake, true, ButtonQuery::Value));
        button(&mut fake, true, ButtonQuery::JustPressed);
        button(&mut fake, false, ButtonQuery::JustUnpressed);
        for call in [
            ControlMouseCall::LeftDouble,
            ControlMouseCall::LeftUp,
            ControlMouseCall::LeftDown,
            ControlMouseCall::RightUp,
            ControlMouseCall::RightDown,
            ControlMouseCall::Move,
        ] {
            handler(&mut fake, 9, 10, call);
        }
        assert_eq!(
            fake.calls(),
            "mouse_l_button()\nentity_just_double_pressed(3)\nmouse_r_button()\nentity_value(4)\nmouse_r_button()\n\
             entity_just_pressed(4)\nmouse_l_button()\nentity_just_unpressed(3)\ncontrol_mouse_left_double(9)\n\
             control_mouse_left_up(9)\ncontrol_mouse_left_down(9)\ncontrol_mouse_right_up(9)\n\
             control_mouse_right_down(9)\ncontrol_mouse_move(9, 10)"
        );
    }

    #[test]
    fn manager_bitmaps_map_to_the_managers_indices() {
        assert_eq!(ee_ui_obj_manager_bitmap(0), 2);
        assert_eq!(ee_ui_obj_manager_bitmap(7), 5);
        assert_eq!(ee_ui_obj_manager_bitmap(17), 20);
    }
}
