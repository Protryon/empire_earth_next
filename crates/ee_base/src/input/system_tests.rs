use super::*;

#[test]
fn initialize_and_shutdown() {
    let _guard = test_system();
    RELATIVE_CALLS.lock().unwrap().clear();
    assert_eq!(unsafe { initialize_globals(0x40 as *mut c_void, false, 0, 300) }, 0);
    let k = system_keyboard();
    let m = system_mouse();
    assert!(!k.is_null() && !m.is_null());
    use crate::input::bindings::{
        fetch_shift_key, initialize_mouse_buttons, key, set_mouse_left_handed, shift_key_up, UiKey,
    };
    use crate::input::hotkey::ScanCode;
    assert!(shift_key_up());
    fetch_shift_key();
    initialize_mouse_buttons(true);
    let left = key(UiKey::LeftMouse);
    let right = key(UiKey::RightMouse);
    assert_ne!(left, 0);
    assert_ne!(right, 0);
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
    assert_eq!(cached.bind_key(ScanCode(0x1e)), 0);
    assert!(cached.is_bound());
    assert_eq!(cached.value(), 0);
    check_system_hotkey(k);
    assert_eq!(cached.value(), 1);
    assert_eq!(cached.normalized_value(), 0x7fff);
    assert!(cached.test(crate::input::hotkey::HotKeyEvent::Pressed));
    assert_ne!(cached.bind_key(ScanCode(256)), 0);
    assert!(!cached.is_bound());
    cached.bind_mouse(3);
    assert!(cached.is_bound());
    cached.clear();
    assert!(!cached.is_bound());
    assert_eq!(UiKey::Shift.value(), 1);
    assert!(!shift_key_up());
    ee_input_mouse_resume_window(m);
    ee_input_keyboard_refresh_now(k);
    ee_input_mouse_refresh_now(m);
    ee_input_shutdown(false);
    assert!(system_keyboard().is_null() && system_mouse().is_null());
    assert_eq!(UiKey::Shift.value(), 0);
    assert!(!shift_key_up());
    fetch_shift_key();
    assert_eq!(key(UiKey::Shift), 0);
    assert_eq!(UiKey::LeftMouse.value(), 0);
    assert_eq!(UiKey::RightMouse.value(), 0);
    ee_input_shutdown(false); // nothing left: only the devices again
    assert_eq!(*RELATIVE_CALLS.lock().unwrap(), vec![(0x40, 1), (0x40, 0), (0x40, 1), (0x40, 0)]);
    ee_input_set_double_press_delay(250);
}

#[test]
fn the_key_names_come_from_the_strings_and_a_missing_one_repeats() {
    let names = key_names(100);
    assert_eq!(names.len(), crate::input::devices::KEY_CODES.len());
    for (i, n) in names.iter().enumerate() {
        assert_eq!(n.last(), Some(&0), "NUL-terminated");
        match crate::util::strings::resource_string_for_get(100 + i as u16) {
            Some(text) => assert_eq!(*n, text),
            None if i > 0 => assert_eq!(*n, names[i - 1]),
            None => assert_eq!(*n, [0]),
        }
    }
    // past the table: every name is the empty first one
    assert!(key_names(60000).iter().all(|n| *n == [0]));
}

fn check_system_hotkey(k: *const EeInputKeyboard) {
    use crate::input::event::KEY_DOWN;
    use crate::input::hotkey::{Event, EventCall, HotKey, HotKeyEvent};
    use crate::input::hotkeyobj::{EeUiHotKey, HotKeyHost};
    use std::sync::Mutex;

    #[derive(Debug)]
    struct Events(Mutex<Vec<Event>>);
    impl HotKeyHost for Events {
        fn event_call(&self, _: HotKey, _: Event, _: EventCall) {}
        fn process(&self, _: HotKey, event: Event) {
            self.0.lock().unwrap().push(event);
        }
    }
    static EVENTS: Events = Events(Mutex::new(Vec::new()));
    let key = EeUiHotKey::new_detached(&EVENTS);
    key.set_modifier(0xe1, 0);
    key.set_key(0x1e);
    key.set_event(HotKeyEvent::JustPressed, 17);
    key.set_event(HotKeyEvent::Pressed, 18);
    assert_eq!(key.key_count(), 2);
    ee_input_keyboard_resume(k, 0);
    ee_input_handle_event(KEY_DOWN, 0x36, 0, 0, 0, 0.0);
    ee_input_keyboard_refresh(k, 10);
    assert!(!key.fire_events());
    ee_input_handle_event(KEY_DOWN, 0x1e, 0, 0, 0, 0.0);
    ee_input_keyboard_refresh(k, 20);
    assert_eq!(EVENTS.value(key.modifier(0)), 1);
    assert_eq!(EVENTS.value(key.key()), 1);
    assert_eq!(EVENTS.keyboard_state(), 1);
    assert!(key.fire_events());
    ee_input_keyboard_refresh(k, 30);
    assert!(key.fire_events());
    assert_eq!(*EVENTS.0.lock().unwrap(), [17, 18]);
    key.release();
}
