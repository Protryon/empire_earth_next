//! The window's input events (`ee_base::plat_ui::event`, from winit) as iced events.
//!
//! Positions are not taken from the platform: the cursor is the game's own pointer, which the frame passes to
//! [`crate::Overlay::frame`] in the game's pixels (so it is exactly where the pointer is drawn, and the fixture's
//! pointer commands move it too).

use ee_base::plat_ui::event::{self as platform, KeyEvent};
use iced_core::keyboard::{self, key, Key, Location, Modifiers};
use iced_core::{input_method, mouse, Event, SmolStr};

/// The platform's mouse button as iced's.
pub fn button(button: platform::MouseButton) -> mouse::Button {
    match button {
        platform::MouseButton::Left => mouse::Button::Left,
        platform::MouseButton::Middle => mouse::Button::Middle,
        platform::MouseButton::Right => mouse::Button::Right,
        platform::MouseButton::Back => mouse::Button::Back,
        platform::MouseButton::Forward => mouse::Button::Forward,
        platform::MouseButton::Other(n) => mouse::Button::Other(n),
    }
}

/// The platform's modifiers as iced [`Modifiers`] (the lock keys have no iced counterpart).
pub fn modifiers(platform: platform::Modifiers) -> Modifiers {
    let mut out = Modifiers::empty();
    for (flag, iced) in [
        (platform::Modifiers::SHIFT, Modifiers::SHIFT),
        (platform::Modifiers::CONTROL, Modifiers::CTRL),
        (platform::Modifiers::ALT, Modifiers::ALT),
        (platform::Modifiers::GUI, Modifiers::LOGO),
    ] {
        if platform.contains(flag) {
            out |= iced;
        }
    }
    out
}

/// A window event as iced's: mouse buttons and the wheel, keys, committed text and the input method's
/// composition, and the window's keyboard focus (a focused text input stops blinking). Ignores pointer motion
/// (the cursor is the game's), keys without a scan code or recognized virtual key, empty commits, and a resize
/// (the screens are laid out at the frame's size).
pub fn to_iced(event: &platform::Event) -> Option<Event> {
    use platform::Event as E;
    Some(match event {
        E::MouseDown(e) => Event::Mouse(mouse::Event::ButtonPressed(button(e.button))),
        E::MouseUp(e) => Event::Mouse(mouse::Event::ButtonReleased(button(e.button))),
        E::MouseWheel { notches, .. } => {
            Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y: *notches } })
        }
        E::KeyDown(key) => key_event(key, true)?,
        E::KeyUp(key) => key_event(key, false)?,
        E::Text(text) if text.is_empty() => return None,
        E::Text(text) => Event::InputMethod(input_method::Event::Commit(text.clone())),
        E::TextEditing { text, selection } => {
            let selection = selection.as_ref().map(|r| {
                let start = r.start.min(text.len());
                start..r.end.clamp(start, text.len())
            });
            Event::InputMethod(input_method::Event::Preedit(text.clone(), selection))
        }
        E::FocusGained { .. } => Event::Window(iced_core::window::Event::Focused),
        E::FocusLost => Event::Window(iced_core::window::Event::Unfocused),
        _ => return None,
    })
}

/// A Win32/PlatKeys virtual key code as an iced [`Key`].
fn virtual_key(vk: u32) -> Option<Key> {
    use key::Named;
    let named = match vk {
        0x08 => Named::Backspace,
        0x09 => Named::Tab,
        0x0D => Named::Enter,
        0x1B => Named::Escape,
        0x20 => Named::Space,
        0x21 => Named::PageUp,
        0x22 => Named::PageDown,
        0x23 => Named::End,
        0x24 => Named::Home,
        0x25 => Named::ArrowLeft,
        0x26 => Named::ArrowUp,
        0x27 => Named::ArrowRight,
        0x28 => Named::ArrowDown,
        0x2D => Named::Insert,
        0x2E => Named::Delete,
        0x70 => Named::F1,
        0x71 => Named::F2,
        0x72 => Named::F3,
        0x73 => Named::F4,
        0x74 => Named::F5,
        0x75 => Named::F6,
        0x76 => Named::F7,
        0x77 => Named::F8,
        0x78 => Named::F9,
        0x79 => Named::F10,
        0x7A => Named::F11,
        0x7B => Named::F12,
        0x30..=0x39 => return Some(Key::Character(SmolStr::from((vk as u8 as char).to_string()))),
        0x41..=0x5A => return Some(Key::Character(SmolStr::from((((vk as u8) + 32) as char).to_string()))),
        _ => return None,
    };
    Some(Key::Named(named))
}

/// Route physical keys even when the logical key is unknown. Otherwise typing a comma in chat
/// also selects an idle military unit on the HUD.
///
/// `text` is left `None` on `KeyPressed` because the platform delivers typed characters separately as
/// [`platform::Event::Text`].
fn key_event(input: &KeyEvent, pressed: bool) -> Option<Event> {
    let key = match virtual_key(input.virtual_key) {
        Some(key) => key,
        None if input.scan_code != 0 => Key::Unidentified,
        None => return None,
    };
    let mods = modifiers(input.modifiers);
    let modified_key = match &key {
        Key::Character(c) if mods.shift() => Key::Character(SmolStr::from(c.to_uppercase())),
        other => other.clone(),
    };
    let physical_key = key::Physical::Unidentified(key::NativeCode::Unidentified);
    let event = if pressed {
        keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            location: Location::Standard,
            modifiers: mods,
            text: None,
            repeat: input.repeat,
        }
    } else {
        keyboard::Event::KeyReleased { key, modified_key, physical_key, location: Location::Standard, modifiers: mods }
    };
    Some(Event::Keyboard(event))
}

/// A platform key press of `virtual_key` with `modifiers`.
#[cfg(test)]
pub(crate) fn key_down(virtual_key: u32, modifiers: platform::Modifiers) -> platform::Event {
    platform::Event::KeyDown(KeyEvent { scan_code: 0, virtual_key, modifiers, repeat: false })
}

/// Whether `event` is a press of Ctrl+V (the paste: the platform's clipboard is read for it).
pub fn is_paste(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(keyboard::Event::KeyPressed { key: Key::Character(c), modifiers, .. })
            if c.as_str() == "v" && modifiers.command()
    )
}

/// Whether `event` is the Escape key (pressed or released).
pub fn is_escape(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(
            keyboard::Event::KeyPressed { key: Key::Named(key::Named::Escape), .. }
                | keyboard::Event::KeyReleased { key: Key::Named(key::Named::Escape), .. }
        )
    )
}

/// A left click at `position` (the fixture's `iclick`): the cursor moves there, presses and releases.
pub fn click_at(position: iced_core::Point) -> [Event; 3] {
    [
        Event::Mouse(mouse::Event::CursorMoved { position }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use key::Named;
    use platform::{Event as P, Modifiers as M, MouseButton, MouseButtonEvent};

    fn key_up(virtual_key: u32, modifiers: M) -> P {
        P::KeyUp(KeyEvent { scan_code: 0, virtual_key, modifiers, repeat: false })
    }

    #[test]
    fn buttons_and_the_wheel_convert() {
        let click = |button| MouseButtonEvent { x: 0, y: 0, button, clicks: 1, modifiers: M::empty() };
        assert_eq!(
            to_iced(&P::MouseDown(click(MouseButton::Left))),
            Some(Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)))
        );
        assert_eq!(
            to_iced(&P::MouseUp(click(MouseButton::Right))),
            Some(Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)))
        );
        assert_eq!(
            to_iced(&P::MouseDown(click(MouseButton::Other(7)))),
            Some(Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Other(7))))
        );
        assert_eq!(
            to_iced(&P::MouseWheel { x: 0, y: 0, notches: -1.0, modifiers: M::empty() }),
            Some(Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 } }))
        );
        assert_eq!(to_iced(&P::MouseMove { x: 0, y: 0, dx: 1, dy: 1, modifiers: M::empty() }), None);
    }

    #[test]
    fn named_keys_and_arrows_convert() {
        let cases = [
            (0x0D, Named::Enter),
            (0x1B, Named::Escape),
            (0x09, Named::Tab),
            (0x08, Named::Backspace),
            (0x2E, Named::Delete),
            (0x25, Named::ArrowLeft),
            (0x26, Named::ArrowUp),
            (0x27, Named::ArrowRight),
            (0x28, Named::ArrowDown),
            (0x24, Named::Home),
            (0x23, Named::End),
        ];
        for (vk, expected) in cases {
            let down = to_iced(&key_down(vk, M::empty()));
            assert!(
                matches!(
                    down,
                    Some(Event::Keyboard(keyboard::Event::KeyPressed {
                        key: Key::Named(n),
                        repeat: false,
                        text: None,
                        ..
                    })) if n == expected
                ),
                "vk 0x{vk:02x} -> {down:?}"
            );
            let up = to_iced(&key_up(vk, M::empty()));
            assert!(
                matches!(up, Some(Event::Keyboard(keyboard::Event::KeyReleased { key: Key::Named(n), .. })) if n == expected),
                "up vk 0x{vk:02x} -> {up:?}"
            );
        }
        assert_eq!(to_iced(&key_down(0, M::empty())), None);
    }

    #[test]
    fn modifiers_and_letters_convert() {
        assert_eq!(
            modifiers(M::SHIFT | M::CONTROL | M::ALT | M::GUI | M::CAPS_LOCK | M::NUM_LOCK),
            Modifiers::SHIFT | Modifiers::CTRL | Modifiers::ALT | Modifiers::LOGO
        );
        let ev =
            to_iced(&P::KeyDown(KeyEvent { scan_code: 0x1e, virtual_key: 0x41, modifiers: M::SHIFT, repeat: true }));
        assert!(matches!(
            ev,
            Some(Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Character(ref k),
                modified_key: Key::Character(ref mk),
                modifiers: m,
                repeat: true,
                ..
            })) if k == "a" && mk == "A" && m == Modifiers::SHIFT
        ));
    }

    #[test]
    fn focus_events_convert_and_others_do_not() {
        assert_eq!(to_iced(&P::FocusGained { pointer: None }), Some(Event::Window(iced_core::window::Event::Focused)));
        assert_eq!(to_iced(&P::FocusLost), Some(Event::Window(iced_core::window::Event::Unfocused)));
        assert_eq!(to_iced(&P::Resized { width: 1, height: 1 }), None, "the frame's size lays the screens out");
        assert_eq!(to_iced(&P::Close), None);
    }

    #[test]
    fn paste_and_escape_are_recognized() {
        let press = |vk, modifiers| to_iced(&key_down(vk, modifiers)).unwrap();
        // the platform's command key: Ctrl, Cmd on macOS
        let command = if cfg!(target_os = "macos") { M::GUI } else { M::CONTROL };
        assert!(is_paste(&press(0x56, command)));
        assert!(!is_paste(&press(0x56, M::empty())), "a plain v is typed");
        assert!(!is_paste(&press(0x43, command)));
        assert!(is_escape(&press(0x1B, M::empty())));
        assert!(is_escape(&to_iced(&key_up(0x1B, M::empty())).unwrap()));
        assert!(!is_escape(&press(0x0D, M::empty())));
    }

    #[test]
    fn text_and_preedit_convert() {
        assert_eq!(
            to_iced(&P::Text("Hello".into())),
            Some(Event::InputMethod(input_method::Event::Commit("Hello".into())))
        );
        assert_eq!(to_iced(&P::Text(String::new())), None);
        let preedit = |selection| to_iced(&P::TextEditing { text: "Hello".into(), selection });
        assert_eq!(
            preedit(Some(1..4)),
            Some(Event::InputMethod(input_method::Event::Preedit("Hello".into(), Some(1..4))))
        );
        assert_eq!(
            preedit(Some(3..9)),
            Some(Event::InputMethod(input_method::Event::Preedit("Hello".into(), Some(3..5))))
        );
        assert_eq!(preedit(None), Some(Event::InputMethod(input_method::Event::Preedit("Hello".into(), None))));
    }
}
