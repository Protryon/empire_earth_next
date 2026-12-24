use super::*;
use crate::input::bindings::{
    initialize_mouse_buttons, set_mouse_left_handed, shift_key_up, shift_pressed, MouseButton,
};
use crate::input::entity::Entity;
use crate::input::hotkey::{HotKeyEvent, ScanCode};

#[test]
fn initialize_and_shutdown() {
    let _guard = test_system();
    RELATIVE_CALLS.lock().clear();
    initialize(true, None, 300);
    let k = keyboard().unwrap();
    let m = mouse().unwrap();
    assert!(shift_key_up());
    initialize_mouse_buttons(true);
    let left = MouseButton::Left.entity();
    let right = MouseButton::Right.entity();
    assert!(left.is_some() && right.is_some());
    assert_ne!(left, right);
    set_mouse_left_handed(true);
    assert_eq!((MouseButton::Left.entity(), MouseButton::Right.entity()), (left, right));
    set_mouse_left_handed(false);
    assert_eq!((MouseButton::Left.entity(), MouseButton::Right.entity()), (right, left));
    set_mouse_left_handed(true);
    initialize_mouse_buttons(false);
    assert_eq!((MouseButton::Left.entity(), MouseButton::Right.entity()), (left, right));
    let entity = |code| Entity::key(ScanCode(code));
    let a = entity(0x1e).unwrap().unwrap();
    assert_eq!(a.value(), 0);
    k.resume_at(0);
    handle_event(DeviceEvent::Key { scan_code: 0x36, down: true });
    handle_event(DeviceEvent::Key { scan_code: 0x1e, down: true });
    k.refresh_at(20);
    assert!(a.test(HotKeyEvent::JustPressed));
    assert_eq!(a.value(), 1);
    assert_eq!(a.normalized_value(), 0x7fff);
    assert!(a.test(HotKeyEvent::Pressed));
    assert_eq!(entity(256), Err(crate::input::InputError::BeyondEnd));
    assert!(shift_pressed());
    assert!(!shift_key_up());
    m.resume();
    k.refresh();
    m.refresh();
    shutdown();
    assert!(keyboard().is_none() && mouse().is_none());
    // a handle taken before the shutdown reads as nothing held and does nothing
    assert_eq!(k.modifiers(), 0);
    assert!(!k.should_update());
    k.refresh();
    assert!(!shift_pressed());
    assert!(!shift_key_up());
    assert_eq!(MouseButton::Left.value(), 0);
    assert_eq!(MouseButton::Right.value(), 0);
    shutdown(); // nothing left: only the devices again
    assert_eq!(*RELATIVE_CALLS.lock(), vec![true, false, true, false]);
}

/// The command panel asks for Shift when a command's hot key fires. No screen binds the key for it.
#[test]
fn shift_is_seen_without_a_binding() {
    let _guard = test_system();
    initialize(false, None, 300);
    let k = keyboard().unwrap();
    k.resume_at(0);
    assert!(!shift_pressed());
    // the right Shift, held
    handle_event(DeviceEvent::Key { scan_code: 0x36, down: true });
    k.refresh_at(10);
    assert!(shift_pressed());
    k.refresh_at(20);
    assert!(shift_pressed());
    handle_event(DeviceEvent::Key { scan_code: 0x36, down: false });
    k.refresh_at(30);
    k.refresh_at(40);
    assert!(!shift_pressed());
    // the left one, tapped within a poll
    handle_event(DeviceEvent::Key { scan_code: 0x2a, down: true });
    handle_event(DeviceEvent::Key { scan_code: 0x2a, down: false });
    k.refresh_at(50);
    assert!(shift_pressed());
    shutdown();
    assert!(!shift_pressed());
}

#[test]
fn the_key_names_come_from_the_strings_and_a_missing_one_repeats() {
    let names = key_names(100);
    assert_eq!(names.len(), crate::input::devices::KEY_CODES.len());
    for (i, n) in names.iter().enumerate() {
        assert!(!n.contains(&0), "no terminator");
        match crate::util::strings::resource_string_for_get(100 + i as u16) {
            Some(text) => assert_eq!(n[..], text[..text.len() - 1]),
            None if i > 0 => assert_eq!(*n, names[i - 1]),
            None => assert!(n.is_empty()),
        }
    }
    // past the table: every name is the empty first one
    assert!(key_names(60000).iter().all(|n| n.is_empty()));
}

/// The window without the focus: the device drops a click, and `is_suspended` says so.
#[test]
fn a_suspended_mouse_drops_a_click_and_says_so() {
    let _g = test_system();
    initialize(false, None, 250);
    let click = |down| handle_event(DeviceEvent::MouseButton { button: 3, down, shift: false });
    let mouse = mouse().unwrap();
    for (suspended, seen) in [(false, 1), (true, 0), (false, 1)] {
        if suspended {
            mouse.suspend();
        } else {
            mouse.resume();
        }
        assert_eq!(mouse.is_suspended(), suspended);
        click(true);
        mouse.refresh_at(0);
        assert_eq!(with_mouse(|m| m.button_changes(4).len()), Some(seen), "suspended {suspended}");
        click(false);
        mouse.refresh_at(0);
    }
    shutdown();
    assert!(!mouse.is_suspended(), "no mouse");
}

/// The window loses the focus with a button down: nothing holds it any more, and no click comes of it.
#[test]
fn a_held_button_is_let_go_when_the_mouse_is_suspended() {
    let _g = test_system();
    initialize(false, None, 250);
    let mouse = mouse().unwrap();
    mouse.resume();
    handle_event(DeviceEvent::MouseButton { button: 3, down: true, shift: false });
    mouse.refresh_at(0);
    let right = || with_mouse(|m| (m.value(4), m.unpressed_amount(4), m.button_changes(4).len())).unwrap();
    assert_eq!(right(), (1, 0, 1));
    handle_event(DeviceEvent::FocusLost);
    mouse.suspend();
    mouse.refresh_at(0);
    assert_eq!(right(), (0, 0, 0));
    mouse.resume();
    mouse.refresh_at(0);
    assert_eq!(right(), (0, 0, 0));
    shutdown();
}

#[test]
fn headless_input_never_changes_window_capture() {
    let _guard = test_system();
    RELATIVE_CALLS.lock().clear();
    initialize(false, None, 250);
    mouse().unwrap().resume();
    shutdown();
    assert!(RELATIVE_CALLS.lock().is_empty());
}
