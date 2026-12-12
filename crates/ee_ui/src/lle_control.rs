//! Control input callbacks and the historical control host replay.

// the logic is the game's hosts (absent from the crate's own tests)
#![cfg_attr(test, allow(dead_code))]

use crate::lle_cpp::Cpp;
#[cfg(test)]
use crate::lle_cpp::HostArgs;
use crate::mouse::{ButtonQuery, ControlMouseCall};
#[cfg(test)]
use crate::obj::EeUiOp as Op;

/// The control's host's moved cases (`UIControl::HostOp`); `None` for the C++ host's.
#[cfg(test)]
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
#[cfg(test)]
pub(crate) fn event_call4<C: Cpp + ?Sized>(c: &mut C, event: usize, b: isize) {
    match b {
        0 => c.event_uninitialize(event),
        1 => c.event_dereference(event),
        2 => c.event_reference(event),
        _ => c.event_initialize(event),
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
#[cfg(test)]
const OBJ_MANAGER_BITMAPS: [u32; 18] = [2, 8, 3, 9, 6, 4, 7, 5, 11, 13, 12, 14, 15, 16, 17, 19, 18, 20];

/// `EeUiOp::ManagerBitmap`'s `a` as the manager's bitmap index.
#[cfg(test)]
pub(crate) fn ee_ui_obj_manager_bitmap(a: isize) -> u32 {
    OBJ_MANAGER_BITMAPS[a as usize]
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
