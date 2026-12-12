//! Shared UI input bindings. The first control, form and manager bind their keys to the system
//! devices. A left-handed mouse swaps the two logical button bindings together.

use super::ffi;
use super::hotkey::{HotKeyEvent, ScanCode};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::RwLock;

/// The shared UI keys (`UIControl`'s statics in the constructor's order: Space, Enter, Control, Alt, End, Home, the
/// arrows, Delete, Backspace, the keypad's End, Home, arrows, Del and Enter, X, C, V, Insert) by their key codes.
pub const CONTROL_KEYS: [u32; 24] = [
    0x39, 0x1c, 0xe0, 0xe2, 0xcf, 0xc7, 0xcb, 0xcd, 0xc8, 0xd0, 0xd3, 0x0e, 0x4f, 0x47, 0x4b, 0x4d, 0x48, 0x50, 0x53,
    0x9c, 0x2d, 0x2e, 0x2f, 0xd2,
];

/// The first slots follow CONTROL_KEYS, followed by the form keys and the mouse bindings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiKey {
    Space = 0,
    Enter,
    Control,
    Alt,
    End,
    Home,
    Left,
    Right,
    Up,
    Down,
    Delete,
    BackSpace,
    NumEnd,
    NumHome,
    NumLeft,
    NumRight,
    NumUp,
    NumDown,
    NumDelete,
    NumEnter,
    Cut,
    Copy,
    Paste,
    Insert,
    Tab,
    Shift,
    LeftMouse,
    RightMouse,
    MouseWheel,
}

const COUNT: usize = UiKey::MouseWheel as usize + 1;
static KEYS: RwLock<[usize; COUNT]> = RwLock::new([0; COUNT]);

fn store(slot: usize, handle: usize) {
    let mut keys = KEYS.write().unwrap_or_else(|e| e.into_inner());
    // The legacy lookup used the first slot for an out-of-range index.
    keys[if slot < COUNT { slot } else { 0 }] = handle;
}

pub fn bind_key(slot: u32, scan: ScanCode) {
    store(slot as usize, ffi::binding(scan).0);
}

pub fn bind_mouse(slot: UiKey, button: u32) {
    store(slot as usize, ffi::mouse_binding(button));
}

pub fn swap_mouse_buttons() {
    KEYS.write().unwrap_or_else(|e| e.into_inner()).swap(UiKey::LeftMouse as usize, UiKey::RightMouse as usize);
}

pub fn key(slot: UiKey) -> usize {
    KEYS.read().unwrap_or_else(|e| e.into_inner())[slot as usize]
}

impl UiKey {
    pub fn value(self) -> i32 {
        ffi::key_value(key(self))
    }

    pub fn normalized_value(self) -> i32 {
        ffi::normalized_value(key(self))
    }

    pub fn test(self, event: HotKeyEvent) -> bool {
        ffi::key_test(key(self), event)
    }
}

/// A screen may select a key or mouse axis in one call and query it in later calls.
/// Only the descriptor is cached. Values and edge transitions always read the current device.
#[derive(Default)]
pub struct CachedBinding(AtomicUsize);

impl CachedBinding {
    pub const fn empty() -> Self {
        Self(AtomicUsize::new(0))
    }

    pub fn bind_key(&self, scan: ScanCode) -> i32 {
        let (handle, result) = ffi::binding(scan);
        self.0.store(handle, Ordering::Relaxed);
        result
    }

    pub fn bind_mouse(&self, button: u32) {
        self.0.store(ffi::mouse_binding(button), Ordering::Relaxed);
    }

    pub fn clear(&self) {
        self.0.store(0, Ordering::Relaxed);
    }

    pub fn is_bound(&self) -> bool {
        self.0.load(Ordering::Relaxed) != 0
    }

    pub fn value(&self) -> i32 {
        ffi::key_value(self.0.load(Ordering::Relaxed))
    }

    pub fn normalized_value(&self) -> i32 {
        ffi::normalized_value(self.0.load(Ordering::Relaxed))
    }

    pub fn test(&self, event: HotKeyEvent) -> bool {
        ffi::key_test(self.0.load(Ordering::Relaxed), event)
    }
}

/// Keyboard actions used by the controls, including keypad alternatives and editing chords.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiKeyPress {
    Control = 0,
    Copy,
    Cut,
    Delete,
    Down,
    End,
    Enter,
    Home,
    Left,
    Paste,
    Right,
    Shift,
    Up,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Query {
    Value(UiKey),
    Pressed(UiKey),
    Released(UiKey),
    NumLockOff,
}

#[cfg(not(test))]
pub fn pressed(which: UiKeyPress) -> bool {
    const VK_NUMLOCK: u32 = 0x90;
    pressed_with(which, &mut |q| match q {
        Query::Value(k) => k.value(),
        Query::Pressed(k) => i32::from(k.test(HotKeyEvent::JustPressed)),
        Query::Released(k) => i32::from(k.test(HotKeyEvent::JustUnpressed)),
        Query::NumLockOff => i32::from(crate::plat_sdl::exports::PlatKeyIsToggled(VK_NUMLOCK) == 0),
    })
}

fn pressed_with(which: UiKeyPress, read: &mut impl FnMut(Query) -> i32) -> bool {
    use Query::*;
    use UiKey as K;
    use UiKeyPress as P;
    fn held(read: &mut impl FnMut(Query) -> i32, k: UiKey) -> bool {
        read(Value(k)) != 0
    }
    fn shift(read: &mut impl FnMut(Query) -> i32) -> bool {
        read(Pressed(K::Shift)) != 0 || held(read, K::Shift)
    }
    fn keypad(read: &mut impl FnMut(Query) -> i32, main: UiKey, num: UiKey) -> bool {
        held(read, main) || read(NumLockOff) != 0 && held(read, num)
    }
    match which {
        P::Control => read(Value(K::Control)) > 0,
        P::Copy => held(read, K::Control) && held(read, K::Copy),
        P::Cut => held(read, K::Control) && held(read, K::Cut) || shift(read) && held(read, K::Delete),
        P::Paste => held(read, K::Control) && held(read, K::Paste) || shift(read) && held(read, K::Insert),
        P::Delete => keypad(read, K::Delete, K::NumDelete),
        P::Down => keypad(read, K::Down, K::NumDown),
        P::End => keypad(read, K::End, K::NumEnd),
        P::Home => keypad(read, K::Home, K::NumHome),
        P::Left => keypad(read, K::Left, K::NumLeft),
        P::Right => keypad(read, K::Right, K::NumRight),
        P::Up => keypad(read, K::Up, K::NumUp),
        P::Enter => read(Released(K::Enter)) != 0 || read(Released(K::NumEnter)) != 0,
        P::Shift => shift(read),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Query::*;
    use UiKey::*;

    /// Each query checks the same short-circuit order as the original form calls.
    #[test]
    fn key_predicates_read_the_slots_in_the_originals_order() {
        fn check(action: UiKeyPress, replies: &[(Query, i32)], expected: bool) {
            let mut replies = replies.iter();
            let answer = pressed_with(action, &mut |q| {
                let &(want, value) = replies.next().expect("unexpected extra query");
                assert_eq!(q, want);
                value
            });
            assert_eq!(answer, expected);
            assert_eq!(replies.next(), None);
        }
        check(
            UiKeyPress::Cut,
            &[(Value(Control), 1), (Value(Cut), 0), (Pressed(Shift), 0), (Value(Shift), 1), (Value(Delete), 1)],
            true,
        );
        check(UiKeyPress::Delete, &[(Value(Delete), 0), (NumLockOff, 1), (Value(NumDelete), 1)], true);
        check(UiKeyPress::Delete, &[(Value(Delete), 0), (NumLockOff, 0)], false);
        check(UiKeyPress::Control, &[(Value(Control), -1)], false);
        check(UiKeyPress::Enter, &[(Released(Enter), 0), (Released(NumEnter), 1)], true);
        check(UiKeyPress::Shift, &[(Pressed(Shift), 1)], true);
    }
}
