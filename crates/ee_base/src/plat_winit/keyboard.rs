//! Translate a window's physical keys, shortcut modifiers and text composition.
//! The window owner stamps the resulting events with the window and time.

use winit::event::{ElementState, Ime, WindowEvent};
use winit::keyboard::{Key, KeyCode, ModifiersState, PhysicalKey};

use crate::plat_ui::event::{Event, KeyEvent, Modifiers};
use crate::plat_ui::keys::{find_scan_code, virtual_key_of, VK_CAPITAL, VK_NUMLOCK, VK_SCROLL};

// USB keyboard usages used by the game's platform key table. Winit's KeyCode
// discriminants are private to winit and don't encode the usage numbers.
#[rustfmt::skip]
const USAGES: &[(KeyCode, i32)] = {
    use KeyCode::*;
    &[
        (KeyA, 4), (KeyB, 5), (KeyC, 6), (KeyD, 7), (KeyE, 8), (KeyF, 9),
        (KeyG, 10), (KeyH, 11), (KeyI, 12), (KeyJ, 13), (KeyK, 14), (KeyL, 15),
        (KeyM, 16), (KeyN, 17), (KeyO, 18), (KeyP, 19), (KeyQ, 20), (KeyR, 21),
        (KeyS, 22), (KeyT, 23), (KeyU, 24), (KeyV, 25), (KeyW, 26), (KeyX, 27),
        (KeyY, 28), (KeyZ, 29),
        (Digit1, 30), (Digit2, 31), (Digit3, 32), (Digit4, 33), (Digit5, 34),
        (Digit6, 35), (Digit7, 36), (Digit8, 37), (Digit9, 38), (Digit0, 39),
        (Enter, 40), (Escape, 41), (Backspace, 42), (Tab, 43), (Space, 44),
        (Minus, 45), (Equal, 46), (BracketLeft, 47), (BracketRight, 48), (Backslash, 49),
        // Usage 50 (non-US hash) shares Backslash's physical position and DIK.
        (Semicolon, 51), (Quote, 52), (Backquote, 53), (Comma, 54), (Period, 55),
        (Slash, 56), (CapsLock, 57),
        (F1, 58), (F2, 59), (F3, 60), (F4, 61), (F5, 62), (F6, 63), (F7, 64),
        (F8, 65), (F9, 66), (F10, 67), (F11, 68), (F12, 69),
        (PrintScreen, 70), (ScrollLock, 71), (Pause, 72), (Insert, 73), (Home, 74),
        (PageUp, 75), (Delete, 76), (End, 77), (PageDown, 78), (ArrowRight, 79),
        (ArrowLeft, 80), (ArrowDown, 81), (ArrowUp, 82),
        (NumLock, 83), (NumpadDivide, 84), (NumpadMultiply, 85), (NumpadSubtract, 86),
        (NumpadAdd, 87), (NumpadEnter, 88), (Numpad1, 89), (Numpad2, 90),
        (Numpad3, 91), (Numpad4, 92), (Numpad5, 93), (Numpad6, 94),
        (Numpad7, 95), (Numpad8, 96), (Numpad9, 97), (Numpad0, 98), (NumpadDecimal, 99),
        (IntlBackslash, 100), (ContextMenu, 101), (Power, 102), (NumpadEqual, 103),
        (F13, 104), (F14, 105), (F15, 106), (NumpadComma, 133), (IntlRo, 135),
        (KanaMode, 136), (IntlYen, 137), (Convert, 138), (NonConvert, 139),
        (ControlLeft, 224), (ShiftLeft, 225), (AltLeft, 226), (SuperLeft, 227),
        (ControlRight, 228), (ShiftRight, 229), (AltRight, 230), (SuperRight, 231),
        (Sleep, 258),
    ]
};

fn key_codes(physical: PhysicalKey, logical: &Key) -> (u32, u32) {
    let scan = USAGES.iter().find(|(code, _)| physical == *code).map_or(0, |&(_, usage)| usage);
    let dik = find_scan_code(scan).map_or(0, |key| u32::from(key.dik));
    // Keypad punctuation has its own VK even when it produces the same text.
    let character = match logical {
        Key::Character(s) if s.len() == 1 && !matches!(scan, 84..=99 | 103 | 133) => {
            u32::from(s.as_bytes()[0].to_ascii_lowercase())
        }
        _ => 0,
    };
    (dik, virtual_key_of(scan, character))
}

#[derive(Default)]
pub(super) struct Keyboard {
    modifiers: Modifiers,
    // Track sides so releasing one Shift while holding the other keeps Shift down.
    sides: [Modifiers; 2],
    scroll_lock: bool,
    composing: bool,
}

impl Keyboard {
    pub(super) fn modifiers(&self) -> Modifiers {
        self.modifiers
    }

    pub(super) fn toggled(&self, vk: u32) -> bool {
        match vk {
            VK_CAPITAL => self.modifiers.contains(Modifiers::CAPS_LOCK),
            VK_NUMLOCK => self.modifiers.contains(Modifiers::NUM_LOCK),
            VK_SCROLL => self.scroll_lock,
            _ => false,
        }
    }

    fn set_modifiers(&mut self, state: ModifiersState) {
        self.modifiers &= Modifiers::CAPS_LOCK | Modifiers::NUM_LOCK;
        for (down, flag) in [
            (state.shift_key(), Modifiers::SHIFT),
            (state.control_key(), Modifiers::CONTROL),
            (state.alt_key(), Modifiers::ALT),
            (state.super_key(), Modifiers::GUI),
        ] {
            if down {
                self.modifiers |= flag;
            }
        }
        for side in &mut self.sides {
            *side &= self.modifiers;
        }
    }

    // Some backends publish ModifiersChanged after the key itself.
    fn modifier_key(&mut self, vk: u32, down: bool, fresh: bool) {
        let flag = match vk {
            0xa0 | 0xa1 => Modifiers::SHIFT,
            0xa2 | 0xa3 => Modifiers::CONTROL,
            0xa4 | 0xa5 => Modifiers::ALT,
            0x5b | 0x5c => Modifiers::GUI,
            _ => {
                // Winit doesn't report the initial lock bits. Repeats and focus
                // synchronization must never flip a lock.
                if down && fresh {
                    match vk {
                        VK_CAPITAL => self.modifiers.toggle(Modifiers::CAPS_LOCK),
                        VK_NUMLOCK => self.modifiers.toggle(Modifiers::NUM_LOCK),
                        VK_SCROLL => self.scroll_lock = !self.scroll_lock,
                        _ => {}
                    }
                }
                return;
            }
        };
        let side = usize::from(matches!(vk, 0xa1 | 0xa3 | 0xa5 | 0x5c));
        if down {
            self.sides[side].insert(flag);
            self.modifiers.insert(flag);
        } else {
            self.sides[side].remove(flag);
            if !self.sides[1 - side].intersects(flag) {
                self.modifiers.remove(flag);
            }
        }
    }

    pub(super) fn event(&mut self, event: &WindowEvent) -> Vec<Event> {
        let mut out = Vec::new();
        match event {
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
                let (scan, vk) = key_codes(event.physical_key, &event.key_without_modifiers());
                self.key(&mut out, (scan, vk), event.state, event.repeat, *is_synthetic, event.text.as_deref());
            }
            WindowEvent::ModifiersChanged(modifiers) => self.set_modifiers(modifiers.state()),
            WindowEvent::Ime(Ime::Preedit(text, selection)) => {
                self.composing = !text.is_empty();
                out.push(preedit(text, *selection));
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                self.composing = false;
                if !text.is_empty() {
                    out.push(Event::Text(text.clone()));
                }
            }
            WindowEvent::Ime(Ime::Disabled) | WindowEvent::Focused(false) => {
                if matches!(event, WindowEvent::Focused(false)) {
                    self.set_modifiers(ModifiersState::empty());
                }
                if std::mem::take(&mut self.composing) {
                    out.push(preedit("", None));
                }
            }
            _ => {}
        }
        out
    }

    fn key(
        &mut self,
        out: &mut Vec<Event>,
        (scan_code, virtual_key): (u32, u32),
        state: ElementState,
        repeat: bool,
        synthetic: bool,
        text: Option<&str>,
    ) {
        let down = state == ElementState::Pressed;
        self.modifier_key(virtual_key, down, !repeat && !synthetic);
        let key = KeyEvent { scan_code, virtual_key, modifiers: self.modifiers, repeat };
        out.push(if down { Event::KeyDown(key) } else { Event::KeyUp(key) });

        // Ctrl shortcuts often carry printable key text. Ctrl+Alt is also how
        // Windows represents AltGr, which must still allow layout text.
        let shortcut = self.modifiers.contains(Modifiers::GUI)
            || self.modifiers & (Modifiers::CONTROL | Modifiers::ALT) == Modifiers::CONTROL;
        if down && !synthetic && !self.composing && !shortcut {
            if let Some(text) = text.filter(|s| !s.is_empty() && !s.chars().any(char::is_control)) {
                out.push(Event::Text(text.to_owned()));
            }
        }
    }
}

// Winit and iced both address the preedit by UTF-8 byte offsets.
fn preedit(text: &str, selection: Option<(usize, usize)>) -> Event {
    let selection = selection.map(|(a, b)| {
        let first = text.floor_char_boundary(a.min(b));
        let last = text.floor_char_boundary(a.max(b));
        first..last
    });
    Event::TextEditing { text: text.to_owned(), selection }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plat_ui::keys::KEYS;
    use winit::keyboard::NamedKey;

    /// An event's variant name.
    fn kind(event: &Event) -> &'static str {
        match event {
            Event::KeyDown(_) => "KeyDown",
            Event::KeyUp(_) => "KeyUp",
            Event::Text(_) => "Text",
            Event::TextEditing { .. } => "TextEditing",
            _ => "other",
        }
    }

    #[test]
    fn every_distinct_game_scan_code_has_one_physical_key() {
        for (index, &(key, usage)) in USAGES.iter().enumerate() {
            assert!(USAGES[..index].iter().all(|&(k, _)| k != key), "{key:?}");
            assert!(find_scan_code(usage).is_some(), "{key:?}");
        }
        for row in KEYS {
            let count = USAGES.iter().filter(|&&(_, usage)| find_scan_code(usage).unwrap().dik == row.dik).count();
            assert_eq!(count, 1, "DIK {:#x}", row.dik);
        }
    }

    #[test]
    fn bindings_follow_physical_position_but_virtual_keys_follow_the_layout() {
        let codes = |code: KeyCode, c: &str| key_codes(code.into(), &Key::Character(c.into()));
        assert_eq!(codes(KeyCode::KeyQ, "a"), (0x10, 0x41));
        assert_eq!(codes(KeyCode::KeyQ, "A"), (0x10, 0x41));
        assert_eq!(codes(KeyCode::KeyQ, "й"), (0x10, 0x51));
        assert_eq!(codes(KeyCode::KeyM, ";"), (0x32, 0xba));
        assert_eq!(codes(KeyCode::Numpad1, "1"), (0x4f, 0x61));
        assert_eq!(codes(KeyCode::NumpadSubtract, "-"), (0x4a, 0x6d));
        assert_eq!(codes(KeyCode::NumpadDecimal, ","), (0x53, 0x6e));
        assert_eq!(key_codes(KeyCode::F11.into(), &Key::Named(NamedKey::F11)), (0x57, 0x7a));
        assert_eq!(key_codes(KeyCode::ControlRight.into(), &Key::Named(NamedKey::Control)), (0x9d, 0xa3));
    }

    #[test]
    fn releasing_one_side_and_focus_changes_preserve_the_right_modifiers() {
        let mut keyboard = Keyboard::default();
        keyboard.modifier_key(0xa0, true, true);
        keyboard.modifier_key(0xa1, true, true);
        keyboard.modifier_key(0xa0, false, true);
        assert_eq!(keyboard.modifiers(), Modifiers::SHIFT);
        keyboard.modifier_key(0xa1, false, true);
        assert_eq!(keyboard.modifiers(), Modifiers::empty());
        keyboard.event(&WindowEvent::ModifiersChanged(ModifiersState::all().into()));
        assert_eq!(keyboard.modifiers(), Modifiers::SHIFT | Modifiers::CONTROL | Modifiers::ALT | Modifiers::GUI);
        keyboard.event(&WindowEvent::Focused(false));
        assert_eq!(keyboard.modifiers(), Modifiers::empty());
    }

    #[test]
    fn repeats_synthetic_presses_and_focus_changes_do_not_flip_locks() {
        let mut keyboard = Keyboard::default();
        for vk in [VK_CAPITAL, VK_NUMLOCK, VK_SCROLL] {
            let mut out = vec![];
            for (repeat, synthetic) in [(false, false), (true, false), (false, true)] {
                keyboard.key(&mut out, (0, vk), ElementState::Pressed, repeat, synthetic, None);
            }
            keyboard.key(&mut out, (0, vk), ElementState::Released, false, false, None);
            assert!(keyboard.toggled(vk));
        }
        keyboard.event(&WindowEvent::Focused(false));
        assert_eq!(keyboard.modifiers(), Modifiers::CAPS_LOCK | Modifiers::NUM_LOCK);
        assert!(keyboard.toggled(VK_SCROLL));
        assert!(!keyboard.toggled(0x41));
        keyboard.modifier_key(VK_CAPITAL, true, true);
        assert_eq!(keyboard.modifiers(), Modifiers::NUM_LOCK);
    }

    #[test]
    fn text_follows_key_down_including_repeat_and_altgr_but_never_shortcuts_or_release() {
        use ElementState::{Pressed, Released};
        let events = |mods, state, repeat, synthetic, text| {
            let mut keyboard = Keyboard::default();
            keyboard.set_modifiers(mods);
            let mut out = vec![];
            keyboard.key(&mut out, (0x1e, 0x41), state, repeat, synthetic, Some(text));
            out.iter().map(kind).collect::<Vec<_>>()
        };
        let plain = ModifiersState::empty();
        let ctrl = ModifiersState::CONTROL;
        let both = ["KeyDown", "Text"];
        assert_eq!(events(plain, Pressed, false, false, "a"), both);
        assert_eq!(events(plain, Pressed, true, false, "a"), both);
        assert_eq!(events(ctrl | ModifiersState::ALT, Pressed, false, false, "@"), both);
        assert_eq!(events(ctrl, Pressed, false, false, "a"), ["KeyDown"]);
        assert_eq!(events(ModifiersState::SUPER, Pressed, false, false, "a"), ["KeyDown"]);
        assert_eq!(events(plain, Pressed, false, true, "a"), ["KeyDown"]);
        assert_eq!(events(plain, Pressed, false, false, "\r"), ["KeyDown"]);
        assert_eq!(events(plain, Released, false, false, "a"), ["KeyUp"]);
    }

    #[test]
    fn preedit_offsets_are_bytes_on_character_boundaries_and_commits_stay_whole() {
        let selection = |text, range| match preedit(text, range) {
            Event::TextEditing { selection, .. } => selection,
            other => panic!("{other:?}"),
        };
        assert_eq!(selection("日本語", Some((6, 3))), Some(3..6));
        assert_eq!(selection("日本語", Some((4, 100))), Some(3..9));
        assert_eq!(selection("a", None), None);
        let long = format!("{}語", "a".repeat(62));
        let mut keyboard = Keyboard::default();
        let commit = keyboard.event(&WindowEvent::Ime(Ime::Commit(long.clone())));
        assert_eq!(commit, [Event::Text(long)]);
        assert!(keyboard.event(&WindowEvent::Ime(Ime::Commit(String::new()))).is_empty());
    }

    #[test]
    fn composition_does_not_echo_key_text_and_clears_when_interrupted() {
        let mut keyboard = Keyboard::default();
        let start = WindowEvent::Ime(Ime::Preedit("あ".into(), Some((3, 3))));
        assert_eq!(kind(&keyboard.event(&start)[0]), "TextEditing");
        let mut out = vec![];
        keyboard.key(&mut out, (0x1e, 0x41), ElementState::Pressed, false, false, Some("a"));
        assert_eq!(out.len(), 1);
        assert_eq!(kind(&out[0]), "KeyDown");
        let clear = WindowEvent::Ime(Ime::Preedit(String::new(), None));
        assert_eq!(kind(&keyboard.event(&clear)[0]), "TextEditing");
        let commit = keyboard.event(&WindowEvent::Ime(Ime::Commit("亜".into())));
        assert_eq!(commit.len(), 1);
        assert_eq!(commit[0], Event::Text("亜".into()));
        assert!(keyboard.event(&WindowEvent::Ime(Ime::Disabled)).is_empty());
        for end in [WindowEvent::Ime(Ime::Disabled), WindowEvent::Focused(false)] {
            keyboard.event(&start);
            assert_eq!(keyboard.event(&end), [Event::TextEditing { text: String::new(), selection: None }]);
            assert!(keyboard.event(&end).is_empty());
        }
    }
}
