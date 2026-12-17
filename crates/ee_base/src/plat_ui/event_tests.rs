use super::*;

#[test]
fn modifier_flags_combine_and_test() {
    let mut m = Modifiers::SHIFT | Modifiers::CONTROL;
    assert!(m.contains(Modifiers::SHIFT));
    assert!(!m.contains(Modifiers::SHIFT | Modifiers::ALT));
    assert!(m.intersects(Modifiers::SHIFT | Modifiers::ALT));
    assert_eq!(m.bits(), 0x3);
    m.remove(Modifiers::SHIFT);
    assert_eq!(m, Modifiers::CONTROL);
    m.toggle(Modifiers::CAPS_LOCK);
    m.set(Modifiers::GUI, true);
    assert_eq!(m.bits(), 0x1a);
    assert_eq!(m & !Modifiers::CONTROL, Modifiers::GUI | Modifiers::CAPS_LOCK);
    assert!(Modifiers::default().is_empty());
    assert_eq!((!Modifiers::empty()).bits(), 0x3f);
}

#[test]
fn modifiers_debug_names_the_flags() {
    assert_eq!(format!("{:?}", Modifiers::empty()), "Modifiers()");
    assert_eq!(format!("{:?}", Modifiers::SHIFT | Modifiers::NUM_LOCK), "Modifiers(SHIFT | NUM_LOCK)");
}

#[test]
fn mouse_buttons_keep_the_game_numbering() {
    let buttons = [MouseButton::Left, MouseButton::Middle, MouseButton::Right, MouseButton::Back, MouseButton::Forward];
    for (n, button) in (1..).zip(buttons) {
        assert_eq!(button.number(), n);
    }
    assert_eq!(MouseButton::Other(9).number(), 9);
}

#[test]
fn events_read_in_the_log() {
    let key = KeyEvent { scan_code: 30, virtual_key: 65, modifiers: Modifiers::SHIFT, repeat: false };
    assert_eq!(
        format!("{:?}", Event::KeyDown(key)),
        "KeyDown(KeyEvent { scan_code: 30, virtual_key: 65, modifiers: Modifiers(SHIFT), repeat: false })"
    );
    assert_eq!(format!("{:?}", Event::Text("a\"b".into())), r#"Text("a\"b")"#);
    assert_eq!(format!("{:?}", Event::Resized { width: 800, height: 600 }), "Resized { width: 800, height: 600 }");
}
