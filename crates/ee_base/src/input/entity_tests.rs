use super::*;
use crate::input::devices::KeyKind;
use crate::input::hotkey::HotKeyEvent::JustPressed;
use crate::input::system::{self, test_system};
use crate::input::DeviceEvent;

#[test]
fn system_keyboard_and_mouse_entities() {
    let _guard = test_system();
    system::initialize(false, None, 250);
    let k = system::keyboard().unwrap();
    let m = system::mouse().unwrap();
    assert_eq!(with_keyboard(|kb| kb.kind(0xe1)), Some(KeyKind::Extended(0x2a, 0x36)));
    let shift = Entity::key(ScanCode(0xe1)).unwrap().unwrap();
    assert_eq!(shift, Entity::Key(0xe1));
    assert_eq!(Entity::key(ScanCode(0)), Ok(None));
    assert_eq!(Entity::key(ScanCode(300)), Err(InputError::BeyondEnd));
    assert_eq!(
        with_keyboard(|kb| shift.name(Some(kb)).unwrap().to_vec()).unwrap(),
        b"SHIFT key (left) and SHIFT key (right)"
    );
    k.resume_at(0);
    system::handle_event(DeviceEvent::Key { scan_code: 0x36, down: true });
    k.refresh_at(10);
    assert!(shift.test(JustPressed) && shift.value() == 1);
    assert_eq!(k.modifiers(), 1);
    assert!(k.should_update());

    let left = Entity::mouse(3).unwrap();
    assert_eq!(Entity::mouse(7), None);
    m.resume();
    system::handle_event(DeviceEvent::MouseButton { button: 1, down: true, shift: false });
    m.refresh_at(10);
    assert!(left.test(JustPressed) && left.index().0 == 3);
    assert_eq!(left.name(None).unwrap(), b"Left button");

    system::shutdown();
    assert_eq!(shift.value(), 0);
    assert!(!left.test(JustPressed));
    assert_eq!(Entity::key(ScanCode(0xe1)), Err(InputError::BeyondEnd));
    assert_eq!(Entity::mouse(3), None);
}

#[test]
fn a_shift_click_survives_one_buffer_or_a_late_mouse_release() {
    let _guard = test_system();
    system::initialize(false, None, 250);
    let mouse = system::mouse().unwrap();
    mouse.resume();
    let right = Entity::mouse(4).unwrap();
    let button = |down, shift| system::handle_event(DeviceEvent::MouseButton { button: 3, down, shift });
    for split in [false, true] {
        button(true, true);
        if split {
            mouse.refresh_at(100);
            assert!(right.shifted_click());
        }
        button(false, false);
        mouse.refresh_at(110);
        assert_eq!(right.test(JustPressed), !split);
        assert!(right.test(HotKeyEvent::JustUnpressed));
        assert_eq!(right.value(), 0);
        assert!(right.shifted_click());
        assert!(!Entity::mouse(3).unwrap().shifted_click());
        mouse.refresh_at(120);
        assert!(!right.shifted_click());
        button(true, false);
        button(false, false);
        mouse.refresh_at(130);
        assert!(!right.shifted_click());
    }
    system::shutdown();
}

#[test]
fn release_and_repress_in_one_refresh_keep_their_own_modifiers() {
    let _guard = test_system();
    system::initialize(false, None, 250);
    let mouse = system::mouse().unwrap();
    mouse.resume();
    let right = Entity::mouse(4).unwrap();
    let button = |down, shift| system::handle_event(DeviceEvent::MouseButton { button: 3, down, shift });
    button(true, true);
    mouse.refresh_at(100);
    button(false, false);
    button(true, false);
    mouse.refresh_at(120);
    assert_eq!(
        right.button_changes(),
        [ButtonChange { down: false, shift: true }, ButtonChange { down: true, shift: false }]
    );
    assert!(Entity::mouse(3).unwrap().button_changes().is_empty());
    button(false, false);
    button(true, true);
    button(false, false);
    mouse.refresh_at(140);
    assert_eq!(
        right.button_changes(),
        [
            ButtonChange { down: false, shift: false },
            ButtonChange { down: true, shift: true },
            ButtonChange { down: false, shift: true },
        ]
    );
    mouse.refresh_at(150);
    assert!(right.button_changes().is_empty());
    system::shutdown();
}

#[test]
fn raw_integers_round_trip_and_reject_others() {
    for e in [Entity::Key(0), Entity::Key(0x1e), Entity::Key(0xff), Entity::Mouse(0), Entity::Mouse(6)] {
        assert_ne!(e.to_raw(), 0);
        assert_eq!(Entity::from_raw(e.to_raw()), Some(e));
    }
    for raw in [0, 1, 0xff, 0x207, 0x300, usize::MAX] {
        assert_eq!(Entity::from_raw(raw), None, "{raw:#x}");
    }
}

#[test]
fn keyboard_names_are_owned_and_need_a_live_keyboard() {
    let _guard = test_system();
    system::initialize(false, None, 250);
    let modifiers = [Some(Entity::Key(0xe1)), None, None];
    let key = Some(Entity::Key(0x1e));
    let label = shortcut_name(modifiers, key);
    assert_eq!(label, b"SHIFT + A");
    assert!(shortcut_name(modifiers, None).is_empty());
    assert!(shortcut_name(modifiers, Some(Entity::Key(0))).is_empty());
    system::shutdown();
    assert!(shortcut_name(modifiers, key).is_empty());
    assert_eq!(label, b"SHIFT + A");
}
