use super::*;
use crate::input::bindings::{
    fetch_shift_key, initialize_mouse_buttons, key, set_mouse_left_handed, shift_key_up, shift_pressed, UiKey,
};
use crate::input::hotkey::{HotKeyEvent, ScanCode};

#[test]
fn initialize_and_shutdown() {
    let _guard = test_system();
    RELATIVE_CALLS.lock().clear();
    initialize(true, None, 300);
    let k = keyboard().unwrap();
    let m = mouse().unwrap();
    assert!(shift_key_up());
    fetch_shift_key();
    initialize_mouse_buttons(true);
    let left = key(UiKey::LeftMouse);
    let right = key(UiKey::RightMouse);
    assert!(left.is_some() && right.is_some());
    assert_ne!(left, right);
    set_mouse_left_handed(true);
    assert_eq!((key(UiKey::LeftMouse), key(UiKey::RightMouse)), (left, right));
    set_mouse_left_handed(false);
    assert_eq!((key(UiKey::LeftMouse), key(UiKey::RightMouse)), (right, left));
    set_mouse_left_handed(true);
    initialize_mouse_buttons(false);
    assert_eq!((key(UiKey::LeftMouse), key(UiKey::RightMouse)), (left, right));
    let cached = crate::input::bindings::CachedBinding::empty();
    assert!(!cached.is_bound());
    assert_eq!(cached.bind_key(ScanCode(0x1e)), Ok(()));
    assert!(cached.is_bound());
    assert_eq!(cached.value(), 0);
    k.resume_at(0);
    handle_event(DeviceEvent::Key { scan_code: 0x36, down: true });
    handle_event(DeviceEvent::Key { scan_code: 0x1e, down: true });
    k.refresh_at(20);
    assert!(cached.test(HotKeyEvent::JustPressed));
    assert_eq!(cached.value(), 1);
    assert_eq!(cached.normalized_value(), 0x7fff);
    assert!(cached.test(HotKeyEvent::Pressed));
    assert_eq!(cached.bind_key(ScanCode(256)), Err(crate::input::InputError::BeyondEnd));
    assert!(!cached.is_bound());
    cached.bind_mouse(3);
    assert!(cached.is_bound());
    cached.clear();
    assert!(!cached.is_bound());
    assert_eq!(UiKey::Shift.value(), 1);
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
    assert_eq!(UiKey::Shift.value(), 0);
    assert!(!shift_key_up());
    fetch_shift_key();
    assert_eq!(key(UiKey::Shift), None);
    assert_eq!(UiKey::LeftMouse.value(), 0);
    assert_eq!(UiKey::RightMouse.value(), 0);
    shutdown(); // nothing left: only the devices again
    assert_eq!(*RELATIVE_CALLS.lock(), vec![true, false, true, false]);
}

/// The command panel asks for Shift when a command's hot key fires. No form has bound the key by then.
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

#[test]
fn headless_input_never_changes_window_capture() {
    let _guard = test_system();
    RELATIVE_CALLS.lock().clear();
    initialize(false, None, 250);
    mouse().unwrap().resume();
    shutdown();
    assert!(RELATIVE_CALLS.lock().is_empty());
}
